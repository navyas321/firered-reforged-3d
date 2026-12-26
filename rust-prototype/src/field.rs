//! Native field bytecode interpreter translated from script.c/scrcmd.c.
//! New behaviour UNVERIFIED. Unsupported commands fail at their exact boundary.
use crate::core::{Data as CoreData, State};
pub use crate::choice_list::Request;
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Deserialize)]
pub struct Data {
    pub revision: String,
    pub bytes: Vec<u8>,
    pub labels: HashMap<String, u32>,
    pub imports: HashMap<u32, String>,
    pub handlers: Vec<String>,
    pub std: Vec<u32>,
    pub texts: HashMap<u32, String>,
    /// Oak's rating of the POKeDEX (prof_pc.c GetProfOaksRatingMessageByCount), imported: tools/import_field.py.
    #[serde(default)]
    pub rating: Rating,
    /// FireRed's MAPSEC_* names in the order of its enum (tools/import_field.py): the number a Pokemon's met location holds is a place in it.
    #[serde(default)]
    pub map_sections: Vec<String>,
    /// The texts this game says differently (own-words.json, own_words.rs), by the address of FireRed's text: the game's line.
    #[serde(skip)]
    pub own: HashMap<u32, String>,
    /// How many bytes of the archive are FireRed's: the game's own scenes' scripts follow them (own_scenes.rs).
    #[serde(skip)]
    pub firered_len: usize,
    /// The addresses of the texts that are the game's own words, not a person's (`SYSTEM_TEXTS`): they carry no speaker's name.
    #[serde(skip)]
    pub system: std::collections::HashSet<u32>,
}

/// FireRed's system texts: the labels of data/text/ pc_transfer.inc, obtain_item.inc, itemfinder.inc, surf.inc, save.inc, white_out.inc,
/// pc.inc, berries.inc and trainer_card.inc ("It was placed in BOX ...", "{PLAYER} found ...", "Obtained the ...", the PC's, the berry
/// tree's, the SAVE's). The game says them over whoever's script runs them (a shop man's, a nurse's): no name tag is theirs.
pub const SYSTEM_TEXTS: &[&str] = &[
    "Text_MonSentToBoxInSomeonesPC",
    "Text_MonSentToBoxInBillsPC",
    "Text_MonSentToBoxSomeonesBoxFull",
    "Text_MonSentToBoxBillsBoxFull",
    "Text_PlayerObtainedTheMon",
    "Text_MonSentToBoxInPC",
    "Text_NoMoreRoomForPokemon",
    "Text_ObtainedTheX",
    "Text_BagIsFull",
    "Text_PutItemAway",
    "Text_FoundOneItem",
    "Text_TooBadBagFull",
    "Text_FoundXCoins",
    "Text_PutCoinsAwayInCoinCase",
    "Text_CoinCaseIsFull",
    "Text_NothingToPutThemIn",
    "Text_FoundXItems",
    "Text_ObtainedTheDecor",
    "Text_NoRoomForAnotherDecor",
    "Text_DecorTransferredToPC",
    "Text_ItemfinderResponding",
    "Text_DugUpItemFromGround",
    "Text_WantToSurf",
    "Text_UsedSurf",
    "Text_CurrentTooFast",
    "gText_WouldYouLikeToSaveTheGame",
    "gText_AlreadySaveFile_WouldLikeToOverwrite",
    "gText_SavingDontTurnOffThePower",
    "gText_PlayerSavedTheGame",
    "gText_SaveFailed2",
    "gText_DifferentGameFile",
    "Text_FirstShouldRestoreMonsHealth",
    "Text_MonsHealedShouldBuyPotions",
    "Text_MonsHealed",
    "Text_WhitedOutLostMoney",
    "Text_WhitedOut",
    "Text_BootedUpPC",
    "Text_AccessWhichPC",
    "Text_AccessedSomeonesPC",
    "Text_OpenedPkmnStorage",
    "Text_AccessedPlayersPC",
    "Text_AccessedBillsPC",
    "PetalburgCity_Gym_Text_GiveEnigmaBerry",
    "Route104_Text_PlantBerriesInSoilTakeThis",
    "Route104_Text_TrainersOftenMakeMonHoldBerries",
    "Route111_Text_WateredPlantsEveryDayTakeBerry",
    "Route111_Text_TryToMakeRedPokeblock",
    "Route111_Text_WhatColorBerriesToLookForToday",
    "Route114_Text_GatheringBerriesForContest",
    "Route114_Text_GoodLuckToYouToo",
    "Route114_Text_WhatBerriesShouldIPlantToday",
    "Route120_Text_PokeblocksExpressionOfLove",
    "Route120_Text_YouUnderstandTakeThis",
    "Route120_Text_OwnImpressionsImportantTakeThis",
    "Route120_Text_BerryIsRareRaiseItWithCare",
    "Route120_Text_IllGetMoreBerriesFromBerryMaster",
    "LilycoveCity_Text_BerrySuitsYou",
    "LilycoveCity_Text_BecauseYoureTrainer",
    "LilycoveCity_Text_PokeblocksSuitPokemon",
    "Route123_BerryMastersHouse_Text_YoureDeservingOfBerry",
    "Route123_BerryMastersHouse_Text_WhyBeStingyTakeAnother",
    "Route123_BerryMastersHouse_Text_VisitPrettyPetalFlowerShop",
    "Route123_BerryMastersHouse_Text_DoneForToday",
    "Route123_BerryMastersHouse_Text_HeardAGoodSayingLately",
    "Route123_BerryMastersHouse_Text_InspirationalTakeThis",
    "Route123_BerryMastersHouse_Text_GoodSayingTakeThis",
    "Route123_BerryMastersHouse_Text_JoyNeverGoesOutOfMyLife",
    "Route123_BerryMastersHouse_Text_Ah",
    "Route104_PrettyPetalFlowerShop_Text_ThisIsPrettyPetalFlowerShop",
    "Route104_PrettyPetalFlowerShop_Text_LearnAboutBerries",
    "Route104_PrettyPetalFlowerShop_Text_IntroLearnAboutBerries",
    "Route104_PrettyPetalFlowerShop_Text_BerriesExplanation",
    "Route104_PrettyPetalFlowerShop_Text_FlowersBringHappiness",
    "Route104_PrettyPetalFlowerShop_Text_YouCanHaveThis",
    "Route104_PrettyPetalFlowerShop_Text_WailmerPailExplanation",
    "Route104_PrettyPetalFlowerShop_Text_ImGrowingFlowers",
    "Route104_PrettyPetalFlowerShop_Text_MachineMixesBerries",
    "SootopolisCity_Text_NameIsKiriHaveOneOfThese",
    "SootopolisCity_Text_GiveYouThisBerryToo",
    "SootopolisCity_Text_WhatKindOfWishInYourName",
    "SootopolisCity_Text_LikeSeasonBornIn",
    "SootopolisCity_Text_ThenILoveAutumn",
    "SootopolisCity_Text_OhDoesntMatter",
    "CeladonCity_GameCorner_Text_TryPokemonPrinter",
    "CeladonCity_GameCorner_Text_DontHaveEnoughMoney",
    "CeladonCity_GameCorner_Text_ChoosePrintType",
    "CeladonCity_GameCorner_Text_BigSmileForPhoto",
    "CeladonCity_GameCorner_Text_PrintIsReadyCheckTrainerCard",
    "FourIsland_House2_Text_WishICouldShowOffStickers",
    "FourIsland_House2_Text_GiveYouStickerIfYouBrag",
    "FourIsland_House2_Text_BragAboutSomethingForMe",
    "FourIsland_House2_Text_BragAboutWhatToday",
    "FourIsland_House2_Text_WowHoFLowest",
    "FourIsland_House2_Text_WowHoFLow",
    "FourIsland_House2_Text_WowHoFHigh",
    "FourIsland_House2_Text_WowHoFHighest",
    "FourIsland_House2_Text_HoFStickerApplied",
    "FourIsland_House2_Text_ComeBackWithBetterStoryHoF",
    "FourIsland_House2_Text_LivingLegendHoF",
    "FourIsland_House2_Text_WowEggsLowest",
    "FourIsland_House2_Text_WowEggsLow",
    "FourIsland_House2_Text_WowEggsHigh",
    "FourIsland_House2_Text_WowEggsHighest",
    "FourIsland_House2_Text_EggStickerApplied",
    "FourIsland_House2_Text_ComeBackWithBetterStoryEggs",
    "FourIsland_House2_Text_LivingLegendEggs",
    "FourIsland_House2_Text_WowLinkWinsLowest",
    "FourIsland_House2_Text_WowLinkWinsLow",
    "FourIsland_House2_Text_WowLinkWinsHigh",
    "FourIsland_House2_Text_WowLinkWinsHighest",
    "FourIsland_House2_Text_VictoryStickerApplied",
    "FourIsland_House2_Text_ComeBackWithBetterStoryLinkWins",
    "FourIsland_House2_Text_LivingLegendLinkWins",
];

/// GetProfOaksRatingMessageByCount's table (prof_pc.c 38-104): the text below each count, the text for all of Kanto but
/// MEW with MEW caught, the complete text, and the text for any other count.
#[derive(Deserialize, Default)]
pub struct Rating {
    pub below: Vec<(u16, String)>,
    pub without_mew: String,
    pub complete: String,
    pub beyond: String,
}

/// KANTO_DEX_COUNT, JOHTO_DEX_COUNT and NATIONAL_DEX_COUNT (include/constants/pokedex.h 424-426: MEW, CELEBI, DEOXYS).
const KANTO_DEX_COUNT: u16 = 151;
const JOHTO_DEX_COUNT: u16 = 251;
const NATIONAL_DEX_COUNT: u16 = 386;

/// GetProfOaksRatingMessageByCount (prof_pc.c 38-104) for `count` caught: the rating text's label and whether the
/// POKeDEX is complete (gSpecialVar_Result). All of Kanto but one with MEW caught is not complete: MEW does not count.
pub fn rating_text(rating: &Rating, count: u16, mew_caught: bool) -> (&str, bool) {
    if let Some((_, text)) = rating.below.iter().find(|(n, _)| count < *n) {
        return (text, false);
    }
    match count {
        c if c == KANTO_DEX_COUNT - 1 && mew_caught => (&rating.without_mew, false),
        c if c == KANTO_DEX_COUNT - 1 || c == KANTO_DEX_COUNT => (&rating.complete, true),
        _ => (&rating.beyond, false),
    }
}

/// HasAllMons (pokedex.c 123-150): every Pokemon caught but MEW, LUGIA, HO-OH, CELEBI, JIRACHI and DEOXYS.
pub fn has_all_mons(caught: impl Fn(u16) -> bool) -> bool {
    (1..KANTO_DEX_COUNT).chain(KANTO_DEX_COUNT + 1..=JOHTO_DEX_COUNT - 3).chain(JOHTO_DEX_COUNT + 1..=NATIONAL_DEX_COUNT - 2).all(caught)
}

/// HasAllKantoMons (pokedex.c 110-121): every Pokemon of the Kanto Dex caught but MEW.
pub fn has_all_kanto_mons(caught: impl Fn(u16) -> bool) -> bool {
    (1..KANTO_DEX_COUNT).all(caught)
}

/// The specials the runner answers itself (the rest go to the field, field_screen.rs): Oak's rating, HasAllMons, the
/// rematch questions (vs_seeker.rs), whether a trainer has been fought, the Pokemon `seteventmon` names, the party's count, the Mystery Gift card's check, the double battle's two-Pokemon check and its refusal line. tools/
/// test_script_coverage.py reads this list.
pub const VM_SPECIALS: [&str; 74] = [
    "DisplayBerryPowderVendorMenu",
    "PrintPlayerBerryPowderAmount",
    "RemoveBerryPowderVendorMenu",
    "Script_HasEnoughBerryPowder",
    "Script_TakeBerryPowder",
    "CheckAddCoins",
    "GetRandomSlotMachineId",
    "Script_HasTrainerBeenFought",
    "GetProfOaksRatingMessage",
    "HasAllMons",
    "HasAllKantoMons",
    "ShouldTryRematchBattle",
    "IsTrainerReadyForRematch",
    "StartRematchBattle",
    "CalculatePlayerPartyCount",
    "ValidateSavedWonderCard",
    "WonderNews_GetRewardInfo",
    "GetPCBoxToSendMon",
    "ShouldShowBoxWasFullMessage",
    "ListMenu",
    "ReturnToListMenu",
    "HasEnoughMonsForDoubleBattle",
    "ShowTrainerCantBattleSpeech",
    "GetTrainerBattleMode",
    "EnterSafariMode",
    "ExitSafariMode",
    "IsThereRoomInAnyBoxForMorePokemon",
    "CreateEnemyEventMon",
    "IsThereMonInRoute5Daycare",
    "CountPartyNonEggMons",
    "CountPartyAliveNonEggMons_IgnoreVar0x8004Slot",
    "GetSelectedMonNicknameAndSpecies",
    "PutMonInRoute5Daycare",
    "GetNumLevelsGainedForRoute5DaycareMon",
    "GetCostToWithdrawRoute5DaycareMon",
    "IsEnoughForCostInVar0x8005",
    "SubtractMoneyFromVar0x8005",
    "IsSelectedMonEgg",
    "GetNumMovesSelectedMonHas",
    "BufferMoveDeleterNicknameAndMove",
    "MoveDeleterForgetMove",
    "GetDaycareState",
    "GetDaycarePokemonCount",
    "GetDaycareMonNicknames",
    "StoreSelectedPokemonInDaycare",
    "GetNumLevelsGainedFromDaycare",
    "GetDaycareCost",
    "DaycareMonReceivedMail",
    "RejectEggFromDayCare",
    "GiveEggFromDaycare",
    "SetDaycareCompatibilityString",
    "ShowFieldMessageStringVar4",
    "BufferBigGuyOrBigGirlString",
    "DoesPlayerPartyContainSpecies",
    "PlayerPartyContainsSpeciesWithPlayerID",
    "SampleResortGorgeousMonAndReward",
    "SetPostgameFlags",
    "CapeBrinkGetMoveToTeachLeadPokemon",
    "HasLearnedAllMovesFromCapeBrinkTutor",
    // The own specials (own_scenes.rs OWN_SPECIALS, numbered from OWN_SPECIAL_BASE): answered below by name, the same as FireRed's.
    "MasterDuelCheck",
    "MasterShowMeCheck",
    "MasterGiveTitle",
    "MasterTitleCount",
    "MasterNextTitle",
    // The bed's and OAK's (0.20.0): the own specials of the other line.
    "BedRestTarget",
    "RestAtBed",
    "JohtoStarterOpen",
    // D-570(1): whether the pier sailor lets the player onto the empty dock (mew_truck::dock_open).
    "MewDockOpen",
    // D-579: the Mega Stone givers' questions (own_scenes.rs): the MEGA EVOLUTION rule, a full-friendship Pokemon, an AERODACTYL in the party.
    "MegaRuleOn",
    "PartyHasFullFriendship",
    "PartyHasAerodactyl",
    // BUG-96db4d66: the ships' flags and the received flags that come with CELIO's tickets (an own script may not set FireRed's flags).
    "SetEventTicketFlags",
    "Script_TryGainNewFanFromCounter",
    "Script_UpdateTrainerFanClubGameClear",
];
impl Data {
    pub fn source() -> Self {
        let mut data: Self = serde_json::from_str(&crate::made(include_str!(concat!(env!("FR3D_DATA_DIR"), "/field.json")))).expect("Original field script archive");
        for row in crate::own_words::table() {
            let at = data.label(&row.label).unwrap_or_else(|e| panic!("own-words.json: {e}"));
            data.own.insert(at, row.line);
        }
        crate::own_scenes::merge_scripts(&mut data);
        data.system = SYSTEM_TEXTS.iter().filter_map(|l| data.labels.get(*l).copied()).collect();
        data
    }
    /// Whether the text at `address` is the game's own telling, not said by the person whose script shows it: one of FireRed's system
    /// texts, or a line in any file that tells what the player did or got ("{PLAYER} handed ...", "Obtained the TRI-PASS!").
    pub fn is_system_text(&self, address: u32) -> bool {
        self.system.contains(&address) || self.texts.get(&address).is_some_and(|text| tells_of_the_player(text))
    }
    /// The game's own line for FireRed's text at `address`, when the table has one (OW-1).
    pub fn own_line(&self, address: u32) -> Option<&str> {
        self.own.get(&address).map(String::as_str)
    }
    pub fn label(&self, name: &str) -> Result<u32, String> {
        self.labels
            .get(name)
            .copied()
            .ok_or_else(|| format!("Missing original script {name}"))
    }
    pub fn text(&self, address: u32) -> Result<&str, String> {
        self.texts.get(&address).map(String::as_str).ok_or_else(|| {
            format!(
                "Unsupported text pointer: {}",
                self.imports
                    .get(&address)
                    .map_or("unmapped", String::as_str)
            )
        })
    }
}
/// A line about the player: no one addresses him so ("{PLAYER}, ..." and "{PLAYER}! ..." are speech).
fn tells_of_the_player(text: &str) -> bool {
    ["{PLAYER} ", "{PLAYER}'s ", "Obtained ", "Received "].iter().any(|start| text.starts_with(start))
}

/// The music commands of a script, by what the C reads (scrcmd.c): the song numbers are the song table's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MusicCmd {
    /// `playbgm song, save`.
    Play { song: u16, save: bool },
    /// `savebgm song`.
    Save(u16),
    /// `fadenewbgm song`.
    FadeNew(u16),
    /// `fadedefaultbgm`.
    FadeDefault,
    /// `fadeoutbgm speed`.
    FadeOut(u8),
    /// `fadeinbgm speed`.
    FadeIn(u8),
}

impl WarpHow {
    /// The way the script command `name` warps (scrcmd.c 720-806).
    pub fn of(name: &str) -> WarpHow {
        match name {
            "warpteleport" => WarpHow::Teleport,
            "warpspinenter" => WarpHow::SpinEnter,
            "warpsilent" => WarpHow::Silent,
            _ => WarpHow::Plain,
        }
    }
    /// Whether the warp plays `SE_EXIT` as it begins: ScrCmd_warp's DoWarp does (field_fadetransition.c 541), the others make their own sounds or none.
    pub fn plays_exit(self) -> bool {
        self == WarpHow::Plain
    }
}

/// How a warp takes the player out and in (scrcmd.c; field_fadetransition.c DoTeleportWarp, DoTeleport2Warp).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WarpHow {
    /// `warp` (DoWarp): the screen fades and `SE_EXIT` plays.
    Plain,
    /// `warpsilent` (DoDiveWarp): the screen fades, nothing else.
    Silent,
    /// `warpteleport`: he spins up out of sight, the screen fades, he spins down in the new map.
    Teleport,
    /// `warpspinenter`: the screen fades, he spins down in the new map facing as he did.
    SpinEnter,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Host {
    ApplyMovement {
        id: u16,
        address: u32,
        map: Option<[u8; 2]>,
    },
    WaitMovement {
        id: u16,
        map: Option<[u8; 2]>,
    },
    Object {
        command: String,
        id: u16,
        values: Vec<u16>,
        map: Option<[u8; 2]>,
    },
    PlayerGender,
    Lock(bool),
    Release(bool),
    FacePlayer,
    Message(u32),
    /// `braillemessage`: the text at the address in the braille window.
    BrailleMessage(u32),
    /// `getbraillestringwidth`: the width of the text at the address, written to VAR_0x8004.
    BrailleWidth(u32),
    CloseMessage,
    WaitMessage,
    WaitButton,
    /// `playse` (false) or `playfanfare` (true) with the song's number.
    Sound(u16, bool),
    /// `waitse` (false: waits while an effect sounds, ScrCmd_waitse) or `waitfanfare` (true).
    WaitSound(bool),
    /// `playmoncry`: the species (VarGet) and the cry mode (CRY_MODE_*).
    PlayCry { species: u16, mode: u16 },
    /// `waitmoncry`.
    WaitCry,
    /// `dofieldeffect` and `waitfieldeffect` with the effect's number (FLDEFF_*): only the Pokemon Center's heal has a
    /// sound; the others are read and left, as before.
    DoFieldEffect(u16),
    WaitFieldEffect(u16),
    Delay(u16),
    /// `animateflash level` (scrcmd.c ScrCmd_animateflash): the dark circle grows from the level the map is at to `level`'s
    /// (flash.rs); the script stops until it is over (ScriptContext_Stop, then Task_WaitForFlashUpdate).
    AnimateFlash(u8),
    /// A list the script asks (LP-12): `yesnobox`, `multichoice`, `multichoicedefault`, `multichoicegrid` and the specials
    /// ListMenu and ReturnToListMenu, as one request; the field shows the list and writes the answer into VAR_RESULT.
    Choice(Request),
    Special {
        name: String,
        destination: Option<u16>,
    },
    WaitState,
    /// A music command of a script (`playbgm`, `savebgm`, `fadenewbgm`, `fadedefaultbgm`, `fadeoutbgm`, `fadeinbgm`).
    Music(MusicCmd),
    /// The wait after `fadeoutbgm`: until the song is paused or stopped (IsBGMPausedOrStopped).
    WaitMusicPause,
    /// `fadescreen mode` and `fadescreenspeed mode, delay` (FADE_FROM_BLACK 0, FADE_TO_BLACK 1, FADE_FROM_WHITE 2, FADE_TO_WHITE 3);
    /// the script waits for the fade (IsPaletteNotActive).
    FadeScreen {
        mode: u8,
        delay: i8,
    },
    /// The wait after a fade.
    WaitScreenFade,
    /// The wait while the player spins up out of sight, before the warp (Task_TeleportWarp case 1: WaitTeleportWarpOutPlayerAnim).
    WaitWarpFx,
    Warp {
        map: [u8; 2],
        warp_id: u8,
        x: u16,
        y: u16,
        /// How the player leaves and arrives (the effects of warp_fx.rs).
        how: WarpHow,
    },
    /// setholewarp / setdivewarp (scrcmd.c 831-852, overworld.c SetFixedHoleWarp / SetFixedDiveWarp): the map the next fall through a hole
    /// (or dive) leads to; the tile and warp number are read and ignored, as FireRed's are (the fall takes the player's own tile).
    FixedWarp {
        hole: bool,
        map: [u8; 2],
    },
    /// warphole (scrcmd.c 757-775): a fall to `map` (None: MAP_UNDEFINED, the map setholewarp set) at the tile the player stands on.
    HoleWarp {
        map: Option<[u8; 2]>,
    },
    Door {
        open: bool,
        x: u16,
        y: u16,
    },
    ShowMonPic {
        species: u16,
        x: u8,
        y: u8,
    },
    HideMonPic,
    TrainerBattle {
        mode: u8,
        trainer: u16,
        flags: u16,
    },
    WildBattle,
    /// `dowildbattle` (scrcmd.c 1945-1950): the battle `setwildbattle` made is fought and the script goes on when it is over
    /// (the special `GetBattleOutcome` then says how it ended).
    DoWildBattle,
    /// The money box (showmoneybox, updatemoneybox: shown; hidemoneybox: hidden), scrcmd.c ScrCmd_*moneybox.
    MoneyBox(bool),
    /// The coins box (showcoinsbox, updatecoinsbox: shown; hidecoinsbox: hidden), scrcmd.c ScrCmd_*coinsbox.
    CoinsBox(bool),
    /// The berry powder vendor's POWDER window (berry_powder.c: DisplayBerryPowderVendorMenu and PrintPlayerBerryPowderAmount shown,
    /// RemoveBerryPowderVendorMenu hidden); the field draws it with what the player holds.
    PowderBox(bool),
    /// `playslotmachine`: the machine of this number (0 to 5, sSlotMachineIndices' lucky draw) is played on its own screen
    /// (slots.rs); the script goes on when the player leaves it.
    PlaySlotMachine(u8),
    /// The shop (pokemart): the address of its item list, .2byte item ids ending with ITEM_NONE.
    Pokemart(u32),
    /// `special StartOldManTutorialBattle` and the `waitstate` after it: the old man's lesson plays as a battle (scripted_battle.rs);
    /// the script goes on when it is over.
    OldManLesson,
    /// A map cell's metatile changed (setmetatile), on the current map, at map coordinates.
    SetMetatile { x: u16, y: u16, metatile: u16, impassable: bool },
    /// `setmaplayoutindex` (scrcmd.c ScrCmd_setmaplayoutindex): the current map takes the second layout of this LAYOUT_ number (Map::set_layout).
    SetMapLayout(u16),
    /// `getplayerxy`: the player's cell goes into the two variables (their numbers), x then y.
    PlayerXy { x: u16, y: u16 },
    /// `setdynamicwarp`: where the doors of a lift lead now (scrcmd.c ScrCmd_setdynamicwarp: the map, the warp id, and x and y
    /// through VarGet). The field keeps it on the game (Game::dynamic_warp).
    DynamicWarp { map: [u8; 2], x: u16, y: u16 },
    /// setescapewarp (ScrCmd_setescapewarp, SetEscapeWarp): where the ESCAPE ROPE and DIG lead from this map on.
    EscapeWarp { map: [u8; 2], x: u16, y: u16 },
}
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    End,
    Host(Host),
    Budget,
}
impl Vm {
    /// Where the battle command sends the script (battle_setup.c BattleSetup_ConfigureTrainerBattle). A trainer
    /// already fought, in the modes FireRed sends through EventScript_TryDoNormalTrainerBattle or
    /// EventScript_TryDoDoubleTrainerBattle (trainer_battle.inc 8-42), runs that script of FireRed's: lock,
    /// faceplayer, the check Script_HasTrainerBeenFought, then gotopostbattlescript: no battle, and the trainer's
    /// own script goes on after the command, to its line for after the battle. (BL-3227: the game went straight to
    /// the battle whenever a beaten trainer was talked to.) A rematch is the VS SEEKER's, which is not in the game.
    fn battle_script(mode: u8, fought: bool) -> &'static str {
        match (fought, mode) {
            // trainerbattle_double (TRAINER_BATTLE_DOUBLE): always FireRed's own script, fought or not (battle_setup.c
            // BattleSetup_ConfigureTrainerBattle returns EventScript_TryDoDoubleTrainerBattle).
            (_, 4) => "EventScript_TryDoDoubleTrainerBattle",
            (true, _) => "EventScript_TryDoNormalTrainerBattle",
            (false, _) => "EventScript_DoNoIntroTrainerBattle",
        }
    }
}
/// PLAYER_HAS_TWO_USABLE_MONS, PLAYER_HAS_ONE_MON and PLAYER_HAS_ONE_USABLE_MON (pokemon.h 197-199).
pub const PLAYER_HAS_TWO_USABLE_MONS: u16 = 0;
pub const PLAYER_HAS_ONE_MON: u16 = 1;
pub const PLAYER_HAS_ONE_USABLE_MON: u16 = 2;

/// GetMonsStateToDoubles (pokemon.c 3769-3787): one Pokemon in the party is 1; otherwise two or more with HP above 0 that are
/// neither empty nor an EGG give 0, and fewer give 2.
pub fn mons_state_to_doubles(party: &[crate::core::Pokemon]) -> u16 {
    const SPECIES_EGG: u16 = 412;
    if party.len() == 1 {
        return PLAYER_HAS_ONE_MON;
    }
    let alive = party.iter().filter(|p| p.hp != 0 && p.species != 0 && p.species != SPECIES_EGG && !p.is_egg).count();
    if alive > 1 {
        PLAYER_HAS_TWO_USABLE_MONS
    } else {
        PLAYER_HAS_ONE_USABLE_MON
    }
}


pub struct Vm {
    pub pc: Option<u32>,
    pub comparison: u8,
    /// What FireRed's one Mansion switch flag means where the player stands: a floor's own in the made house
    /// (world_layer.rs `switch_flag`), FireRed's everywhere else (None).
    pub switch_flag: Option<u16>,
    pub locals: [u32; 4],
    pub strings: [String; 3],
    stack: Vec<u32>,
    pub fault: Option<String>,
    pub post_battle_pc: Option<u32>,
    pub battle_mode: u8,
    pub battle_trainer: u16,
    pub battle_flags: u16,
    /// The trainerbattle command's texts (their addresses): the trainer's line when it loses (STRINGID_TRAINER1LOSETEXT,
    /// gTrainerDefeatSpeech_A) and, for an early rival, when it wins (STRINGID_TRAINER1WINTEXT). 0 when none.
    pub battle_defeat_text: u32,
    pub battle_victory_text: u32,
    /// The trainerbattle command's intro text (its address; 0 when it has none or the trainer was fought already) and how far
    /// the intro has been shown: FireRed's EventScript_DoTrainerBattle shows it (ShowTrainerIntroSpeech, waitmessage,
    /// waitbuttonpress) before dotrainerbattle (BL-3274: BROCK, and every trainer, began with no words).
    pub battle_intro: u32,
    /// A double trainer battle's third text (its address): the line for a player without two usable Pokemon
    /// (sTrainerCantBattleSpeech, ShowTrainerCantBattleSpeech). 0 when the command has none.
    pub battle_not_enough_text: u32,
    intro_stage: u8,
    /// A trainer not yet beaten has been locked (his command's `lock`) and faces the player next (`faceplayer`).
    face_pending: bool,
    /// A text the script shows in place of an original one (its address), as raw script text: Oak's aide's last line
    /// under the EXP. SHARE row ON (D-297, A-149). None otherwise.
    pub text_override: Option<(u32, String)>,
    /// gStringVar4: the text a special wrote for `msgbox gStringVar4` to show (the Trainer Tower's speeches), in the field text's form.
    pub string4: Option<String>,
    /// gStringVar4 as the Four Island Day Care woman's compatibility line leaves it (breeding.rs): what `ShowFieldMessageStringVar4` shows. None otherwise.
    pub string_var4: Option<String>,
    /// gFieldEffectArguments (field_effect.c): what `setfieldeffectargument` stored for the field effect that follows
    /// (a field move's party slot is argument 0).
    pub field_effect_arguments: [i16; 8],
    /// The kind of the lent default Pokemon a technique's effect runs with (field_move.rs FH-18): its "slot" is LENT_SLOT; None when a
    /// team Pokemon does it.
    pub lent: Option<u16>,
    /// What `setwildbattle` made (species, level, held item), for the battle a special or `dowildbattle` then starts.
    pub wild: Option<(u16, u8, u16)>,
    /// What `setwarp` stored (scrcmd.c ScrCmd_setwarp, SetWarpDestination): the map (group, number) and the tile the player is taken to when
    /// the script is over (FireRed's WarpIntoMap, safari_zone.c CB2_EndSafariBattle). The field takes it at the script's end.
    pub set_warp: Option<([u8; 2], u16, u16)>,
}

/// FireRed's flag for the aide's EXP. SHARE (include/constants/flags.h FLAG_GOT_EXP_SHARE_FROM_OAKS_AIDE).
pub const FLAG_GOT_EXP_SHARE_FROM_OAKS_AIDE: u16 = 0x256;
/// The aide's scripts on Route 15 (data/maps/Route15_WestEntrance_2F/scripts.inc), by label.
const AIDE_SCRIPTS: [&str; 3] = [
    "Route15_WestEntrance_2F_EventScript_Aide",
    "Route15_WestEntrance_2F_EventScript_AlreadyGotExpShare",
    "Route15_WestEntrance_2F_EventScript_GetAideRequestInfo",
];
/// The aide's line that explains the EXP. SHARE itself.
const AIDE_EXPLAIN: &str = "Route15_WestEntrance_2F_Text_ExplainExpShare";
/// JE-2: OAK's aide in the Route 11 gate (data/maps/Route11_EastEntrance_2F/scripts.inc), who gives the ITEMFINDER at 30 kinds caught: the
/// last line of both his talks (the one that gives it and every later one) explains it, and under Modern one line follows it.
const JUDGE_AIDE_EXPLAIN: &str = "Route11_EastEntrance_2F_Text_ExplainItemfinder";
/// BADGE STAT BOOSTS off (Modern): the BADGE GUIDE in Cerulean's house drops the stat line of a badge that raised a stat (BOULDER, THUNDER,
/// SOUL, VOLCANO) and keeps what still holds: the move the badge lets the player use outside of battle. The obedience lines (CASCADE,
/// RAINBOW, MARSH, EARTH) stay as FireRed's: the disobedience they tell of is the game's own rule (owner's decision). With the rule on the
/// house is FireRed's own, unchanged.
const BADGE_GUIDE_MODERN: [(&str, &str); 4] = [
    ("CeruleanCity_House1_Text_AttackStatFlash", "This BADGE lets you use the move\\nFLASH outside of battle."),
    ("CeruleanCity_House1_Text_SpeedStatFly", "This BADGE lets you use the move\\nFLY outside of battle."),
    ("CeruleanCity_House1_Text_DefenseStatSurf", "This BADGE lets you use the move\\nSURF outside of battle."),
    ("CeruleanCity_House1_Text_SpStatsWaterfall", "This BADGE lets you use the move\\nWATERFALL outside of battle."),
];

/// JE-6: the Pokemon Center nurse's line before she takes the team (pkmn_center_nurse.inc, EventScript_PkmnCenterNurse_HealPkmn).
const NURSE_TAKES_TEAM: &str = "Text_TakeYourPkmnForFewSeconds";

/// Whether `pc` is inside one of the aide's scripts: each from its label to the next label of the archive (worked out
/// once: the archive is the pinned one).
fn in_aide(data: &Data, pc: u32) -> bool {
    static RANGES: std::sync::OnceLock<Vec<(u32, u32)>> = std::sync::OnceLock::new();
    let ranges = RANGES.get_or_init(|| {
        AIDE_SCRIPTS
            .iter()
            .filter_map(|l| data.labels.get(*l))
            .map(|&start| (start, data.labels.values().filter(|&&a| a > start).min().copied().unwrap_or(u32::MAX)))
            .collect()
    });
    ranges.iter().any(|(start, end)| (*start..*end).contains(&pc))
}

/// Under the EXP. SHARE row ON (D-297 ES-4, ES-5), the aide's script as FireRed wrote it reads: the item EXP. SHARE as
/// the LUCKY EGG; his flag as "either reward handed" when checked, and the LUCKY EGG's own flag (game-flags.json) when
/// set. Under OFF nothing changes.
struct AideOn {
    exp_share: u16,
    lucky_egg: u16,
}
impl AideOn {
    fn item(&self, id: u16) -> u16 {
        if id == self.exp_share { self.lucky_egg } else { id }
    }
}
impl Vm {
    /// EventScript_DoTrainerBattle's end: the trainer's intro line, the wait for it to print and for a button, then the battle. The
    /// command that asked (`dotrainerbattle`, or the rematch's `StartRematchBattle`) is run again for each step until the intro has
    /// been through (BL-3274); `at` is where it stands.
    fn battle_host(&mut self, at: u32) -> Host {
        if self.battle_intro != 0 {
            let stage = self.intro_stage;
            self.intro_stage += 1;
            match stage {
                0 => {
                    self.pc = Some(at);
                    return Host::Message(self.battle_intro);
                }
                1 => {
                    self.pc = Some(at);
                    return Host::WaitMessage;
                }
                2 => {
                    self.pc = Some(at);
                    return Host::WaitButton;
                }
                _ => self.battle_intro = 0,
            }
        }
        Host::TrainerBattle { mode: self.battle_mode, trainer: self.battle_trainer, flags: self.battle_flags }
    }
    pub fn start(data: &Data, label: &str) -> Result<Self, String> {
        Ok(Self {
            pc: Some(data.label(label)?),
            switch_flag: None,
            comparison: 0,
            locals: [0; 4],
            strings: Default::default(),
            stack: Vec::new(),
            fault: None,
            post_battle_pc: None,
            battle_mode: 0,
            battle_trainer: 0,
            battle_flags: 0,
            battle_defeat_text: 0,
            battle_victory_text: 0,
            battle_intro: 0,
            battle_not_enough_text: 0,
            intro_stage: 0,
            face_pending: false,
            text_override: None,
            string4: None,
            string_var4: None,
            field_effect_arguments: [0; 8],
            lent: None,
            wild: None,
            set_warp: None,
        })
    }
    pub fn at(data: &Data, address: u32) -> Result<Self, String> {
        if address as usize >= data.bytes.len() {
            return Err("Invalid scene address".into());
        }
        let mut vm = Self::start(data, "EventScript_Return")?;
        vm.pc = Some(address);
        Ok(vm)
    }
    /// The battle mode of the `trainerbattle` the script stands at (the byte after the command): a trainer who sees the player is
    /// fought in the mode his own command names.
    pub fn peek_battle_mode(&self, data: &Data) -> Option<u8> {
        self.peek_trainer(data)?;
        data.bytes.get(self.pc? as usize + 1).copied()
    }
    pub fn peek_trainer(&self, data: &Data) -> Option<u16> {
        let pc = self.pc? as usize;
        let opcode = data.bytes.get(pc)?;
        let handler = data.handlers.get(*opcode as usize)?;
        let name = handler.strip_prefix("ScrCmd_").unwrap_or(handler);
        if name == "trainerbattle" {
            let trainer_low = data.bytes.get(pc + 2)?;
            let trainer_high = data.bytes.get(pc + 3)?;
            Some(u16::from(*trainer_low) | (u16::from(*trainer_high) << 8))
        } else {
            None
        }
    }
    fn read(&mut self, data: &Data, n: usize) -> Result<u32, String> {
        let p = self.pc.ok_or("Stopped script read")? as usize;
        let slice = data
            .bytes
            .get(p..p + n)
            .ok_or("Script read outside archive")?;
        let mut value = 0;
        for (i, &b) in slice.iter().enumerate() {
            value |= u32::from(b) << (8 * i);
        }
        self.pc = Some((p + n) as u32);
        Ok(value)
    }
    fn byte(&mut self, data: &Data) -> Result<u8, String> {
        Ok(self.read(data, 1)? as u8)
    }
    fn half(&mut self, data: &Data) -> Result<u16, String> {
        Ok(self.read(data, 2)? as u16)
    }
    fn word(&mut self, data: &Data) -> Result<u32, String> {
        self.read(data, 4)
    }
    fn value(&mut self, data: &Data, state: &State) -> Result<u16, String> {
        state.events.var_get(self.half(data)?)
    }
    fn variable(state: &State, id: u16) -> Result<u16, String> {
        if id < 0x4000 {
            return Err("Invalid variable pointer".into());
        }
        state.events.var_get(id)
    }
    fn write(state: &mut State, id: u16, value: u16) -> Result<(), String> {
        if !state.events.var_set(id, value)? {
            return Err("Invalid variable destination".into());
        }
        Ok(())
    }
    fn result(state: &mut State, value: u16) -> Result<(), String> {
        Self::write(state, 0x800d, value)
    }
    /// Calls the archive's script `label` from the command after the one just run (`call`): a special that goes on with an own script,
    /// whose `return` brings the script back to what follows the special.
    pub fn call_label(&mut self, data: &Data, label: &str) -> Result<(), String> {
        let address = data.label(label)?;
        self.jump(data, address, true)
    }
    fn jump(&mut self, data: &Data, address: u32, call: bool) -> Result<(), String> {
        if address as usize >= data.bytes.len() {
            return Err(format!(
                "Unsupported script pointer: {}",
                data.imports
                    .get(&address)
                    .map_or("unmapped", String::as_str)
            ));
        }
        // ScriptPush silently refuses the 20th entry, but ScriptCall still jumps.
        if call && self.stack.len() + 1 < 20 {
            self.stack.push(self.pc.ok_or("Stopped script call")?);
        }
        self.pc = if address == 0 { None } else { Some(address) };
        Ok(())
    }
    fn condition(&self, n: u8) -> Result<bool, String> {
        match n {
            0 => Ok(self.comparison == 0),
            1 => Ok(self.comparison == 1),
            2 => Ok(self.comparison == 2),
            3 => Ok(self.comparison <= 1),
            4 => Ok(self.comparison >= 1),
            5 => Ok(self.comparison != 1),
            _ => Err("Invalid comparison condition".into()),
        }
    }
    fn compare(&mut self, a: u16, b: u16) {
        self.comparison = if a < b {
            0
        } else if a == b {
            1
        } else {
            2
        };
    }
    /// Runs source handlers until a host callback/yield/end or a scheduling budget.
    pub fn run(
        &mut self,
        data: &Data,
        core: &CoreData,
        state: &mut State,
        budget: usize,
    ) -> Result<Step, String> {
        if let Some(fault) = &self.fault {
            return Err(fault.clone());
        }
        // The game's own scripts ask which world they run in (SV-11 to SV-14): VAR_GAME_MODERN_WORLD is 1 where the preset has what FireRed
        // does not (`Rules::beyond_kanto`). Only the runner writes it; FireRed's scripts never read it.
        let _ = state.events.var_set(crate::own_scenes::VAR_GAME_MODERN_WORLD, u16::from(state.rules().beyond_kanto()));
        for _ in 0..budget {
            let Some(pc) = self.pc else {
                return Ok(Step::End);
            };
            if self.face_pending {
                self.face_pending = false;
                return Ok(Step::Host(Host::FacePlayer));
            }
            let result = self.command(data, core, state);
            match result {
                Ok(Some(host)) => return Ok(Step::Host(host)),
                Ok(None) => {}
                Err(e) => {
                    let label = data
                        .labels
                        .iter()
                        .filter(|(_, a)| **a <= pc)
                        .max_by_key(|(_, a)| **a)
                        .map(|(name, _)| name.as_str())
                        .unwrap_or("unlabelled");
                    let error = format!("Field script stopped at {label}: {e}");
                    self.fault = Some(error.clone());
                    self.pc = None;
                    return Err(error);
                }
            }
        }
        if self.pc.is_none() {
            Ok(Step::End)
        } else {
            Ok(Step::Budget)
        }
    }
    fn command(
        &mut self,
        data: &Data,
        core: &CoreData,
        state: &mut State,
    ) -> Result<Option<Host>, String> {
        let at = self.pc.unwrap_or(0);
        let aide = (state.rules().exp_share() && in_aide(data, at))
            .then(|| Some(AideOn { exp_share: *core.ids.get("ITEM_EXP_SHARE")?, lucky_egg: *core.ids.get("ITEM_LUCKY_EGG")? }))
            .flatten();
        let opcode = self.byte(data)?;
        let Some(handler) = data.handlers.get(opcode as usize) else {
            self.pc = None;
            return Ok(None);
        };
        let name = handler.strip_prefix("ScrCmd_").unwrap_or(handler);
        match name {
            "nop" | "nop1" => {}
            "end" => self.pc = None,
            "return" => self.pc = self.stack.pop(),
            "goto" | "call" => {
                let address = self.word(data)?;
                self.jump(data, address, name == "call")?;
            }
            "goto_if" | "call_if" => {
                let c = self.byte(data)?;
                let address = self.word(data)?;
                if self.condition(c)? {
                    self.jump(data, address, name == "call_if")?;
                }
            }
            "gotostd" | "callstd" | "gotostd_if" | "callstd_if" => {
                let condition = if name.ends_with("_if") {
                    Some(self.byte(data)?)
                } else {
                    None
                };
                let index = self.byte(data)? as usize;
                if condition
                    .map(|c| self.condition(c))
                    .transpose()?
                    .unwrap_or(true)
                {
                    // Source ignores a standard-script index beyond gStdScriptsEnd.
                    if let Some(&address) = data.std.get(index) {
                        self.jump(data, address, name.starts_with("call"))?;
                    }
                }
            }
            "loadword" | "loadbyte" => {
                let i = self.byte(data)? as usize;
                let value = if name == "loadword" {
                    self.word(data)?
                } else {
                    u32::from(self.byte(data)?)
                };
                *self.locals.get_mut(i).ok_or("Invalid local index")? = value;
                // A-149: under ON the aide's last line is FireRed's own LUCKY EGG description, no word changed, its first
                // line a page of its own as his line has it.
                if aide.is_some() && data.labels.get(AIDE_EXPLAIN) == Some(&value) {
                    let egg = core.ids.get("ITEM_LUCKY_EGG").and_then(|id| core.items.get(id));
                    let text = egg.and_then(|i| i.fields.get("description_english")).and_then(|v| v.as_str()).ok_or("Missing LUCKY EGG description")?;
                    self.text_override = Some((value, text.replacen("\\n", "\\p", 1) + "$"));
                }
                // JE-2: under Modern the aide of Route 11 adds one line after his own about the ITEMFINDER, and the JUDGE is the player's
                // (a save already past him gets it on the next talk, which says the same last line).
                if state.rules().modern_extras() && data.labels.get(JUDGE_AIDE_EXPLAIN) == Some(&value) {
                    let own = data.text(value)?.trim_end_matches('$');
                    self.text_override = Some((value, format!("{own}\\p{}$", crate::judge::AIDE_LINE)));
                    state.events.flag_set(crate::game_flags::id(crate::game_flags::JUDGE_FROM_OAKS_AIDE));
                }
                if !state.rules().badge_boost() {
                    if let Some((_, line)) = BADGE_GUIDE_MODERN.iter().find(|(label, _)| data.labels.get(*label) == Some(&value)) {
                        self.text_override = Some((value, format!("{line}$")));
                    }
                }
            }
            "copylocal" => {
                let a = self.byte(data)? as usize;
                let b = self.byte(data)? as usize;
                let v = *self.locals.get(b).ok_or("Invalid local index")?;
                *self.locals.get_mut(a).ok_or("Invalid local index")? = v;
            }
            "setvar" | "copyvar" | "setorcopyvar" | "addvar" | "subvar" => {
                let id = self.half(data)?;
                let operand = self.half(data)?;
                let value = match name {
                    "setvar" => operand,
                    "copyvar" => Self::variable(state, operand)?,
                    // msgreceiveditem's item (VAR_0x8000) under ON in the aide's script: the LUCKY EGG.
                    "setorcopyvar" => aide.as_ref().map_or(state.events.var_get(operand)?, |a| a.item(state.events.var_get(operand).unwrap_or(operand))),
                    "addvar" => Self::variable(state, id)?.wrapping_add(operand),
                    _ => Self::variable(state, id)?.wrapping_sub(state.events.var_get(operand)?),
                };
                Self::write(state, id, value)?;
            }
            "compare_var_to_value" | "compare_var_to_var" => {
                let id = self.half(data)?;
                let b = self.half(data)?;
                let a = Self::variable(state, id)?;
                self.compare(
                    a,
                    if name.ends_with("_var") {
                        Self::variable(state, b)?
                    } else {
                        b
                    },
                );
            }
            "compare_local_to_local" | "compare_local_to_value" => {
                let i = self.byte(data)? as usize;
                let b = self.byte(data)?;
                let a = *self.locals.get(i).ok_or("Invalid local index")? as u8;
                let b = if name.ends_with("_local") {
                    *self.locals.get(b as usize).ok_or("Invalid local index")? as u8
                } else {
                    b
                };
                self.compare(u16::from(a), u16::from(b));
            }
            "setflag" | "clearflag" | "checkflag" => {
                let mut id = self.half(data)?;
                if id == crate::world_layer::MANSION_SWITCH {
                    id = self.switch_flag.unwrap_or(id);
                }
                if aide.is_some() && id == FLAG_GOT_EXP_SHARE_FROM_OAKS_AIDE && name != "clearflag" {
                    let egg = crate::game_flags::id(crate::game_flags::LUCKY_EGG_FROM_OAKS_AIDE);
                    if name == "setflag" {
                        state.events.flag_set(egg);
                    } else {
                        self.comparison = u8::from(state.events.flag_get(egg) || state.events.flag_get(id));
                    }
                    return Ok(None);
                }
                match name {
                    "setflag" => {
                        state.events.flag_set(id);
                    }
                    "clearflag" => {
                        state.events.flag_clear(id);
                    }
                    _ => self.comparison = u8::from(state.script_flag(id)),
                }
            }
            "settrainerflag" | "cleartrainerflag" | "checktrainerflag" => {
                let id = self.value(data, state)?.wrapping_add(0x500);
                match name {
                    "settrainerflag" => {
                        state.events.flag_set(id);
                    }
                    "cleartrainerflag" => {
                        state.events.flag_clear(id);
                    }
                    _ => self.comparison = u8::from(state.events.flag_get(id)),
                }
            }
            "random" => {
                let max = self.value(data, state)?;
                if max == 0 {
                    return Err("Random modulo zero".into());
                }
                let result = state.rng.next16() % max;
                Self::result(state, result)?;
            }
            "additem" | "removeitem" | "checkitem" | "checkitemspace" => {
                let item = self.value(data, state)?;
                let item = aide.as_ref().map_or(item, |a| a.item(item));
                let quantity = u16::from(self.value(data, state)? as u8);
                let result = match name {
                    "additem" => state.bag.add(core, &mut state.events, item, quantity),
                    "removeitem" => state.bag.remove(core, item, quantity),
                    "checkitem" => state.bag.has(core, item, quantity),
                    _ => state.bag.has_space(core, item, quantity),
                };
                // the quest log: a key item of the story coming to hand (item.c AddBagItem)
                if name == "additem" && result {
                    state.quest_events.extend(crate::quest_log_uses::story_item(item));
                }
                Self::result(state, u16::from(result))?;
            }
            "checkitemtype" => {
                let item = self.value(data, state)?;
                let pocket = core.pocket(item).map_or(0, |p| (p as u16) + 1);
                Self::result(state, pocket)?;
            }
            "getpartysize" => Self::result(state, state.party.len() as u16)?,
            // scrcmd.c 1777: VAR_RESULT = the first party slot that knows the move (an egg never does: the game has none),
            // PARTY_SIZE when none; VAR_0x8004 = its species. The move is the script's own number, not a variable.
            "checkpartymove" => {
                let mv = self.half(data)?;
                let found = state.party.iter().take(6).position(|m| m.moves.contains(&mv) && mv != 0);
                Self::result(state, found.map_or(6, |i| i as u16))?;
                if let Some(i) = found {
                    Self::write(state, 0x8004, state.party[i].species)?;
                }
            }
            // scrcmd.c 2051: gFieldEffectArguments[n] = (s16)VarGet(value).
            "setfieldeffectargument" => {
                let n = self.byte(data)? as usize;
                let value = self.value(data, state)? as i16;
                *self.field_effect_arguments.get_mut(n).ok_or("Invalid field effect argument")? = value;
            }
            // scrcmd.c 1669: the string variable gets the move's name.
            "buffermovename" => {
                let i = self.byte(data)? as usize;
                let id = self.value(data, state)?;
                *self.strings.get_mut(i).ok_or("Invalid string buffer")? = crate::learn::move_label_of(core, id);
            }
            // scrcmd.c 1615: the string variable gets the nickname of party slot VarGet(arg) (the kind's own name when it has none).
            "bufferpartymonnick" => {
                let i = self.byte(data)? as usize;
                let slot = usize::from(self.value(data, state)?);
                let m = state.party.get(slot).ok_or("Invalid party slot")?;
                let name = m.nickname.clone().unwrap_or_else(|| core.species_label(m.species));
                *self.strings.get_mut(i).ok_or("Invalid string buffer")? = name;
            }
            "addmoney" | "removemoney" | "checkmoney" => {
                let amount = self.word(data)?;
                let ignore = self.byte(data)?;
                if ignore == 0 {
                    match name {
                        "addmoney" => state.add_money(amount),
                        "removemoney" => state.remove_money(amount),
                        _ => Self::result(state, u16::from(state.money >= amount))?,
                    }
                }
            }
            "textcolor" => {
                let color = u16::from(self.byte(data)?);
                let old = state.events.var_get(0x8012)?;
                Self::write(state, 0x8013, old)?;
                Self::write(state, 0x8012, color)?;
            }
            "bufferitemname" => {
                let i = self.byte(data)? as usize;
                let id = self.value(data, state)?;
                let id = aide.as_ref().map_or(id, |a| a.item(id));
                let item = core.items.get(&id).ok_or("Unsupported item name")?;
                let text = item
                    .fields
                    .get("english")
                    .and_then(|v| v.as_str())
                    .ok_or("Missing item name")?;
                *self.strings.get_mut(i).ok_or("Invalid string buffer")? = text.into();
            }
            "bufferitemnameplural" => {
                let i = self.byte(data)? as usize;
                let id = self.value(data, state)?;
                let quantity = self.value(data, state)?;
                let item = core.items.get(&id).ok_or("Unsupported item name")?;
                let text = item
                    .fields
                    .get("english")
                    .and_then(|v| v.as_str())
                    .ok_or("Missing item name")?;
                let mut name = text.to_string();
                let poke_ball_id = core.ids.get("ITEM_POKE_BALL").copied().unwrap_or(4);
                if id == poke_ball_id && quantity >= 2 {
                    name.push('S');
                }
                *self.strings.get_mut(i).ok_or("Invalid string buffer")? = name;
            }
            "bufferstring" => {
                let i = self.byte(data)? as usize;
                let address = self.word(data)?;
                *self.strings.get_mut(i).ok_or("Invalid string buffer")? =
                    data.text(address)?.trim_end_matches('$').into();
            }
            "bufferstdstring" => {
                let i = self.byte(data)? as usize;
                let index = self.value(data, state)?;
                // gStdStringPtrs (script_menu.c 574): FireRed's own words, imported (tools/import_core.py).
                let text = core.text.std_strings.get(usize::from(index)).ok_or_else(|| format!("Unknown std string {index}"))?;
                *self.strings.get_mut(i).ok_or("Invalid string buffer")? = text.clone();
            }
            "applymovement" | "applymovementat" => {
                let id = self.value(data, state)?;
                let address = self.word(data)?;
                let map = if name.ends_with("at") {
                    Some([self.byte(data)?, self.byte(data)?])
                } else {
                    None
                };
                return Ok(Some(Host::ApplyMovement { id, address, map }));
            }
            "waitmovement" | "waitmovementat" => {
                let id = self.value(data, state)?;
                let map = if name.ends_with("at") {
                    Some([self.byte(data)?, self.byte(data)?])
                } else {
                    None
                };
                return Ok(Some(Host::WaitMovement { id, map }));
            }
            "addobject"
            | "addobjectat"
            | "removeobject"
            | "removeobjectat"
            | "hideobjectat"
            | "showobjectat"
            | "setobjectxy"
            | "setobjectxyperm"
            | "copyobjectxytoperm"
            | "turnobject"
            | "setobjectmovementtype" => {
                let id = self.value(data, state)?;
                let mut values = Vec::new();
                if name == "setobjectxy" || name == "setobjectxyperm" {
                    values.push(self.value(data, state)?);
                    values.push(self.value(data, state)?);
                }
                if name == "turnobject" || name == "setobjectmovementtype" {
                    values.push(self.byte(data)? as u16);
                }
                let map = if name.ends_with("at") {
                    Some([self.byte(data)?, self.byte(data)?])
                } else {
                    None
                };
                return Ok(Some(Host::Object {
                    command: name.into(),
                    id,
                    values,
                    map,
                }));
            }
            // ScrCmd_setweather and ScrCmd_doweather (scrcmd.c 685-703): the field's weather. The kind it is told is kept (weather.rs): the
            // Navel Rock summit's HO-OH scene clears the summit's shade with it. `setweather` only says which weather (SetSavedWeather); `doweather`
            // puts it into force (SetNextWeather(GetSavedWeather())), and the light follows from there.
            "setweather" => {
                // SetSavedWeather's TranslateWeatherNum (weather.rs `translate`): a weather this game does not draw is the script's error.
                let kind = self.value(data, state)?;
                crate::weather::translate(kind).map_err(|e| format!("setweather: {e}"))?;
                state.weather_next = Some(kind);
            }
            "doweather" => {
                if state.weather_next.is_some() {
                    state.weather = state.weather_next;
                }
            }
            "setworldmapflag" => {
                let id = self.half(data)?;
                // the quest log: a town or a landmark come to for the first time (QuestLog_CheckNewlyEnteredMap)
                if !state.events.flag_get(id) {
                    state.quest_events.push((crate::quest_log::ev::ARRIVED, vec![0]));
                }
                state.events.flag_set(id);
            }
            "setrespawn" => {
                state.respawn = self.value(data, state)?;
            }
            "checkplayergender" => return Ok(Some(Host::PlayerGender)),
            "lock" | "lockall" => return Ok(Some(Host::Lock(name == "lockall"))),
            "release" | "releaseall" => return Ok(Some(Host::Release(name == "releaseall"))),
            "faceplayer" => return Ok(Some(Host::FacePlayer)),
            "message" => {
                let address = self.word(data)?;
                let address = if address == 0 { self.locals[0] } else { address };
                // JE-6: under Modern the nurse, before she takes the team, says that a member may be infected with POKeRUS.
                if state.rules().modern_extras() && crate::pokerus::team_infected(&state.party) && data.labels.get(NURSE_TAKES_TEAM) == Some(&address) {
                    let own = data.text(address)?;
                    self.text_override = Some((address, format!("{}{own}", crate::pokerus::NURSE_LINE)));
                }
                return Ok(Some(Host::Message(address)));
            }
            "closemessage" => return Ok(Some(Host::CloseMessage)),
            "waitmessage" => return Ok(Some(Host::WaitMessage)),
            "waitbuttonpress" => return Ok(Some(Host::WaitButton)),
            "playse" | "playfanfare" => {
                let song = self.half(data)?;
                return Ok(Some(Host::Sound(song, name == "playfanfare")));
            }
            "waitse" | "waitfanfare" => return Ok(Some(Host::WaitSound(name == "waitfanfare"))),
            "delay" => {
                let frames = self.half(data)?;
                return Ok(Some(Host::Delay(frames)));
            }
            // The five commands that ask for a list (scrcmd.c 1411-1492), each with its own bytes: the place, the set, the row
            // the cursor starts on (multichoicedefault), the columns (multichoicegrid) and the flag.
            "yesnobox" => {
                let (left, top) = (self.byte(data)?, self.byte(data)?);
                return Ok(Some(Host::Choice(Request::YesNo { left, top })));
            }
            "multichoice" => {
                let (left, top, id, flag) = (self.byte(data)?, self.byte(data)?, self.byte(data)?, self.byte(data)?);
                return Ok(Some(Host::Choice(Request::Multichoice { left, top, id, default: 0, flag })));
            }
            "multichoicedefault" => {
                let (left, top, id, default, flag) = (self.byte(data)?, self.byte(data)?, self.byte(data)?, self.byte(data)?, self.byte(data)?);
                return Ok(Some(Host::Choice(Request::Multichoice { left, top, id, default, flag })));
            }
            "incrementgamestat" => {
                let _stat = self.byte(data)?;
            }
            // scrcmd.c ScrCmd_setstepcallback (705-709): ActivatePerStepCallback(ScriptReadByte). The one script that sets one is the Icefall
            // Cave 1F's OnResume (STEP_CB_ICE, include/constants/field_tasks.h 8); the field runs the ice's step rule by the map
            // (`specials_rest::ice_step`). Any other callback is not built and stops the script by name.
            "setstepcallback" => {
                const STEP_CB_ICE: u8 = 4;
                let callback = self.byte(data)?;
                if callback != STEP_CB_ICE {
                    return Err(format!("Unported step callback {callback} (setstepcallback; only STEP_CB_ICE is built)"));
                }
            }
            // scrcmd.c ScrCmd_animateflash: AnimateFlash(ScriptReadByte), then ScriptContext_Stop.
            "animateflash" => return Ok(Some(Host::AnimateFlash(self.byte(data)?))),
            // scrcmd.c ScrCmd_setflashlevel: SetFlashLevel(VarGet(half)). The level is never kept apart here: it is what the map's
            // header and FLAG_SYS_FLASH_ACTIVE say at every moment (flash::level_here, SetDefaultFlashLevel's rule), which
            // is what this command leaves it at in the one script that calls it (EventScript_FldEffFlash: 0 after the flag).
            "setflashlevel" => {
                self.value(data, state)?;
            }
            "dofieldeffect" => return Ok(Some(Host::DoFieldEffect(self.value(data, state)?))),
            "waitfieldeffect" => return Ok(Some(Host::WaitFieldEffect(self.value(data, state)?))),
            "waitstate" => return Ok(Some(Host::WaitState)),
            // The money box (scrcmd.c ScrCmd_showmoneybox / hidemoneybox / updatemoneybox): x, y and, for show and
            // update, whether it is drawn at all. The field keeps it shown or hidden; the amount is the player's.
            "showmoneybox" | "updatemoneybox" => {
                let (_x, _y, disable) = (self.byte(data)?, self.byte(data)?, self.byte(data)?);
                return Ok(Some(Host::MoneyBox(disable == 0)));
            }
            // ScrCmd_hidemoneybox reads nothing; the macro's two 0 bytes after it run as two nops (opcode 0).
            "hidemoneybox" => return Ok(Some(Host::MoneyBox(false))),
            // scrcmd.c 1859-1885: the coins box (the COIN CASE's COINS, drawn by the field); its place is the original's tile, which
            // the game's own boxes do not need, so the two bytes are read and the box is shown or hidden.
            "showcoinsbox" | "updatecoinsbox" => {
                let (_x, _y) = (self.byte(data)?, self.byte(data)?);
                return Ok(Some(Host::CoinsBox(true)));
            }
            "hidecoinsbox" => {
                let (_x, _y) = (self.byte(data)?, self.byte(data)?);
                return Ok(Some(Host::CoinsBox(false)));
            }
            // scrcmd.c 2197-2223 (coins.c): checkcoins puts the coins in the variable it names (as written, not through VarGet);
            // addcoins and removecoins answer in VAR_RESULT, FALSE when it worked and TRUE when it did not.
            "checkcoins" => {
                let id = self.half(data)?;
                let coins = state.coins;
                Self::write(state, id, coins)?;
            }
            "addcoins" => {
                let amount = self.value(data, state)?;
                let added = state.add_coins(amount);
                Self::result(state, u16::from(!added))?;
            }
            "removecoins" => {
                let amount = self.value(data, state)?;
                let taken = state.remove_coins(amount);
                Self::result(state, u16::from(!taken))?;
            }
            // scrcmd.c 1979-1986: the machine's number through VarGet; the player plays it on its own screen.
            "playslotmachine" => {
                let machine = self.value(data, state)? as u8;
                return Ok(Some(Host::PlaySlotMachine(machine)));
            }
            "pokemart" => return Ok(Some(Host::Pokemart(self.word(data)?))),
            // scrcmd.c ScrCmd_setmetatile: x, y, the metatile and whether it blocks, each through VarGet.
            // ScrCmd_getplayerxy (scrcmd.c 867-875): two variables read as they are written (GetVarPointer, not VarGet), the
            // player's x and y (gSaveBlock1Ptr->pos) put in them. The field knows where the player stands.
            "getplayerxy" => {
                let (x, y) = (self.half(data)?, self.half(data)?);
                return Ok(Some(Host::PlayerXy { x, y }));
            }
            "setmetatile" => {
                let (x, y) = (self.value(data, state)?, self.value(data, state)?);
                let (metatile, impassable) = (self.value(data, state)?, self.value(data, state)? != 0);
                return Ok(Some(Host::SetMetatile { x, y, metatile, impassable }));
            }
            // ScrCmd_setmaplayoutindex: SetCurrentMapLayout(VarGet(ScriptReadHalfword)).
            "setmaplayoutindex" => {
                let layout = self.value(data, state)?;
                return Ok(Some(Host::SetMapLayout(layout)));
            }
            // The message box's frame: a sign's or the usual one (ScrCmd_signmsg / normalmsg). The field draws one
            // box for both.
            "signmsg" | "normalmsg" => {}
            // A cry, and the wait for it (ScrCmd_playmoncry: VarGet(species), the mode as written; SOUND-cries.md CR-4).
            "playmoncry" => {
                // ScrCmd_playmoncry: both operands go through VarGet.
                let species = self.value(data, state)?;
                let mode = self.value(data, state)?;
                return Ok(Some(Host::PlayCry { species, mode }));
            }
            "waitmoncry" => return Ok(Some(Host::WaitCry)),
            // A choice laid out in a grid (ScrCmd_multichoicegrid): the set in `columns` columns.
            "multichoicegrid" => {
                let (left, top, id, columns, flag) = (self.byte(data)?, self.byte(data)?, self.byte(data)?, self.byte(data)?, self.byte(data)?);
                return Ok(Some(Host::Choice(Request::Grid { left, top, id, columns, flag })));
            }
            "special" | "specialvar" => {
                let destination = if name == "specialvar" {
                    Some(self.half(data)?)
                } else {
                    None
                };
                let index = self.half(data)?;
                let name = if index >= crate::own_scenes::OWN_SPECIAL_BASE {
                    // An own special (own_scenes.rs OWN_SPECIALS): past FireRed's table, answered below.
                    crate::own_scenes::OWN_SPECIALS.get(usize::from(index - crate::own_scenes::OWN_SPECIAL_BASE)).ok_or("Invalid own special")?.to_string()
                } else {
                    let table = data.label("gSpecials")? as usize + usize::from(index) * 4;
                    let address = data
                        .bytes
                        .get(table..table + 4)
                        .ok_or("Invalid special index")?;
                    let address = u32::from_le_bytes(address.try_into().unwrap());
                    data.imports
                        .get(&address)
                        .ok_or("Unresolved special")?
                        .clone()
                };
                let result = destination.unwrap_or(0x800d);
                match name.as_str() {
                    // The Master Trainers' own specials (0.25.0, master_trainers.rs): the kind is VAR_0x8004's.
                    // MasterDuelCheck: the verdict's code (0 ready, 1 no Pokemon of the kind, 2 no Pokemon at all, 3 beaten today, 4 the rule is off).
                    "MasterDuelCheck" => {
                        let kind = state.events.var_get(0x8004)?;
                        let verdict = crate::master_trainers::verdict(state, kind, crate::master_trainers::today());
                        state.events.var_set(result, verdict.code())?;
                        return Ok(None);
                    }
                    // MasterShowMeCheck (MT-5): 0 a Pokemon of the kind at level 70 or above is in the team, 1 none is, 2 the title is won already.
                    "MasterShowMeCheck" => {
                        let kind = state.events.var_get(0x8004)?;
                        let code = if !state.rules().master_trainers() {
                            1
                        } else if state.masters.won.contains_key(&kind) {
                            2
                        } else if crate::master_trainers::show_me_bar(state, kind) {
                            0
                        } else {
                            1
                        };
                        state.events.var_set(result, code)?;
                        return Ok(None);
                    }
                    // MasterGiveTitle: the title of the kind is won (a show-me trainer's); TRUE when it makes the GRAND MASTER.
                    "MasterGiveTitle" => {
                        let kind = state.events.var_get(0x8004)?;
                        let grand = crate::master_trainers::record_win(state, kind, crate::master_trainers::today());
                        state.events.var_set(result, u16::from(grand))?;
                        return Ok(None);
                    }
                    // MasterTitleCount: how many titles the player can show (the GRAND MASTER counts).
                    "MasterTitleCount" => {
                        state.events.var_set(result, state.masters.titles().len() as u16)?;
                        return Ok(None);
                    }
                    // MasterNextTitle (MT-7): the title after the shown one is the shown one now; its kind's name is {STR_VAR_1} ("GRAND" for the GRAND MASTER).
                    "MasterNextTitle" => {
                        let next = state.masters.next_title(state.masters.shown);
                        state.masters.shown = next;
                        self.strings[0] = if next == crate::master_trainers::GRAND { "GRAND".to_string() } else { core.species_label(next) };
                        return Ok(None);
                    }
                    // GetProfOaksRatingMessage (prof_pc.c 106-109): ShowFieldMessage of the rating for VAR_0x8004's count,
                    // VAR_RESULT TRUE when complete; the script waits on it (waitmessage) as on any message.
                    "GetProfOaksRatingMessage" => {
                        let count = state.events.var_get(0x8004)?;
                        let (text, complete) = rating_text(&data.rating, count, state.pokedex.caught_national(KANTO_DEX_COUNT));
                        state.events.var_set(0x800d, u16::from(complete))?;
                        return Ok(Some(Host::Message(data.label(text)?)));
                    }
                    // The bed (TD-5, own special): VAR_RESULT is 0 when there is nothing to rest through (PC CLOCK, ALWAYS DAY), 1 when the
                    // bed offers a rest until night, 2 until morning.
                    "BedRestTarget" => {
                        let offer = crate::daynight::bed_offer(state.rules().day_night(), state.day_time);
                        state.events.var_set(result, match offer {
                            None => 0,
                            Some(crate::daynight::Rest::UntilNight) => 1,
                            Some(crate::daynight::Rest::UntilMorning) => 2,
                        })?;
                        return Ok(None);
                    }
                    // Script_UpdateTrainerFanClubGameClear: the Hall of Fame's own script calls it as the game is cleared (hall_of_fame.inc
                    // EventScript_SetDefeatedEliteFourFlagsVars): the two tickets of the event islands (AL-4a, AL-4b) and the Fan Club's first fans.
                    "Script_UpdateTrainerFanClubGameClear" => {
                        crate::fan_club::game_clear(core, state)?;
                        return Ok(None);
                    }
                    // Script_TryGainNewFanFromCounter: each League room's script, once its trainer is beaten (VAR_0x8004 the room's counter).
                    "Script_TryGainNewFanFromCounter" => {
                        crate::fan_club::try_gain_from_counter(state)?;
                        return Ok(None);
                    }
                    // BUG-96db4d66: CELIO's tickets open the two ships as the Hall of Fame's do (State::set_event_ticket_flags).
                    "SetEventTicketFlags" => {
                        state.set_event_ticket_flags();
                        return Ok(None);
                    }
                    // D-570(1): the pier sailor's answer once the S.S. ANNE has left: 1 when he lets the player onto the empty dock.
                    "MewDockOpen" => {
                        state.events.var_set(result, u16::from(crate::mew_truck::dock_open(state)))?;
                        return Ok(None);
                    }
                    // D-579: Giovanni's stones and the three new givers ask these (own-scenes.json).
                    "MegaRuleOn" => {
                        state.events.var_set(result, u16::from(state.rules().mega_evolution()))?;
                        return Ok(None);
                    }
                    "PartyHasFullFriendship" => {
                        state.events.var_set(result, u16::from(state.party.iter().any(|m| !m.is_egg && m.friendship == 255)))?;
                        return Ok(None);
                    }
                    "PartyHasAerodactyl" => {
                        state.events.var_set(result, u16::from(state.party.iter().any(|m| !m.is_egg && m.species == 142)))?;
                        return Ok(None);
                    }
                    // PX-10: how many Johto starters OAK can give now (own_scenes::johto_starters_open).
                    "JohtoStarterOpen" => {
                        state.events.var_set(result, crate::own_scenes::johto_starters_open(state))?;
                        return Ok(None);
                    }
                    // The rest itself: the game's time moves to the next 20:00 or 07:00. Nothing else changes (no healing).
                    "RestAtBed" => {
                        if let Some(rest) = crate::daynight::bed_offer(state.rules().day_night(), state.day_time) {
                            state.day_time = crate::daynight::rest_until(rest);
                        }
                        return Ok(None);
                    }
                    // HasAllMons (pokedex.c 123-150).
                    "HasAllMons" => {
                        state.events.var_set(result, u16::from(has_all_mons(|n| state.pokedex.caught_national(n))))?;
                        return Ok(None);
                    }
                    // HasAllKantoMons (pokedex.c 110-121): every Pokemon of the Kanto Dex caught but MEW (the Condominiums' designer,
                    // the trainer card's star).
                    "HasAllKantoMons" => {
                        state.events.var_set(result, u16::from(has_all_kanto_mons(|n| state.pokedex.caught_national(n))))?;
                        return Ok(None);
                    }
                    // ShouldTryRematchBattle (vs_seeker.c 1013-1045): TRUE when the trainer of the command just run is in the table and
                    // the object talked to (VAR_LAST_TALKED) has a mark, or when his first team has been fought (so a beaten table
                    // trainer always takes the rematch script's way, and IsTrainerReadyForRematch says whether a battle follows).
                    "ShouldTryRematchBattle" => {
                        let marked = state.vs_seeker.is_ready(state.events.var_get(0x800f)?);
                        let answer = crate::vs_seeker::should_try(&core.rematches, self.battle_trainer, marked, &|t| state.events.flag_get(crate::vs_seeker::TRAINER_FLAGS_START + t));
                        state.events.var_set(result, u16::from(answer))?;
                        return Ok(None);
                    }
                    // IsTrainerReadyForRematch (vs_seeker.c 1086-1102): the rematch's trainer is in the table and the object talked to
                    // has a mark.
                    "IsTrainerReadyForRematch" => {
                        let marked = state.vs_seeker.is_ready(state.events.var_get(0x800f)?);
                        state.events.var_set(result, u16::from(crate::vs_seeker::ready_for_rematch(&core.rematches, self.battle_trainer, marked)))?;
                        return Ok(None);
                    }
                    // StartRematchBattle (battle_setup.c 1000-1007): the battle with the team the rematch command chose. FireRed's script
                    // shows the intro speech just before it (ShowTrainerIntroSpeech, waitmessage, waitbuttonpress); here the intro goes
                    // through the steps `dotrainerbattle` has for it, and the battle follows as a battle of the command's own mode (5 or 7).
                    "StartRematchBattle" => return Ok(Some(self.battle_host(at))),
                    // GetTrainerBattleMode (battle_setup.c 855-858): the mode of the battle command being run (sTrainerBattleMode;
                    // EventScript_DoTrainerBattle, trainer_battle.inc 115, reads it after the battle: a double's 4 matches none of the
                    // continue-script modes and ends the script as a single battle's does).
                    "GetTrainerBattleMode" => {
                        state.events.var_set(result, u16::from(self.battle_mode))?;
                        return Ok(None);
                    }
                    // Script_HasTrainerBeenFought (battle_setup.c 865-868): the flag of the trainer of the battle
                    // command being run, TRAINER_FLAGS_START + its number.
                    "Script_HasTrainerBeenFought" => {
                        state.events.var_set(result, u16::from(state.events.flag_get(0x500 + self.battle_trainer)))?;
                        return Ok(None);
                    }
                    // ValidateSavedWonderCard (mystery_gift.c 180-189): TRUE only for a saved Wonder Card. The game has no
                    // Mystery Gift, so no card can be saved: FALSE, and a Center's 2F hides its deliveryman as FireRed does.
                    "ValidateSavedWonderCard" => {
                        state.events.var_set(result, 0)?;
                        return Ok(None);
                    }
                    // WonderNews_GetRewardInfo (wonder_news.c 68-75): NEWS_REWARD_NONE (0) when Mystery Gift is off or no
                    // Wonder News is saved; the game has neither, so Cerulean House 4's man says there is nothing new.
                    "WonderNews_GetRewardInfo" => {
                        state.events.var_set(result, 0)?;
                        return Ok(None);
                    }
                    // EnterSafariMode (safari_zone.c 28-34): the Safari game's flag, 30 SAFARI BALLs and 600 steps.
                    "EnterSafariMode" => {
                        state.events.flag_set(crate::safari::SAFARI_MODE_FLAG);
                        state.safari_balls = crate::safari::START_BALLS;
                        state.safari_steps = crate::safari::START_STEPS;
                        return Ok(None);
                    }
                    // ExitSafariMode (safari_zone.c 36-40): the flag cleared, no balls, no steps.
                    "ExitSafariMode" => {
                        state.events.flag_clear(crate::safari::SAFARI_MODE_FLAG);
                        state.safari_balls = 0;
                        state.safari_steps = 0;
                        return Ok(None);
                    }
                    // IsThereRoomInAnyBoxForMorePokemon (field_specials.c): TRUE when some box has a free place.
                    "IsThereRoomInAnyBoxForMorePokemon" => {
                        let room = state.storage.boxes.iter().any(|slots| slots.iter().any(Option::is_none));
                        state.events.var_set(result, u16::from(room))?;
                        return Ok(None);
                    }
                    // GetPCBoxToSendMon (field_specials.c 1980-1983): the box last sent to before this send.
                    "GetPCBoxToSendMon" => {
                        state.events.var_set(result, u16::from(state.pc_box_to_send_mon))?;
                        return Ok(None);
                    }
                    // ShouldShowBoxWasFullMessage (field_specials.c 1985-1993): once per destination box, and only when it
                    // is not the box the player has open.
                    "ShouldShowBoxWasFullMessage" => {
                        use crate::core::{FLAG_SHOWN_BOX_WAS_FULL_MESSAGE, VAR_PC_BOX_TO_SEND_MON};
                        let show = !state.events.flag_get(FLAG_SHOWN_BOX_WAS_FULL_MESSAGE)
                            && u16::from(state.storage.current_box) != state.events.var_get(VAR_PC_BOX_TO_SEND_MON)?;
                        if show {
                            state.events.flag_set(FLAG_SHOWN_BOX_WAS_FULL_MESSAGE);
                        }
                        state.events.var_set(result, u16::from(show))?;
                        return Ok(None);
                    }
                    // ListMenu (field_specials.c 1164-1255): the list is VAR_0x8004's; ReturnToListMenu (1469-1482) gives the
                    // suspended one its input again. Both are the field's list (choice_list.rs), asked as any list is.
                    "ListMenu" => return Ok(Some(Host::Choice(Request::ListMenu { id: state.events.var_get(crate::choice_list::VAR_0X8004)? }))),
                    "ReturnToListMenu" => return Ok(Some(Host::Choice(Request::ReturnToListMenu))),
                    // CheckAddCoins (field_specials.c 719-725): FALSE when the coins in VAR_RESULT (checkcoins just put them
                    // there) and the amount in VAR_0x8006 together pass 9999, else TRUE.
                    "CheckAddCoins" => {
                        let (held, more) = (u32::from(state.events.var_get(0x800d)?), u32::from(state.events.var_get(0x8006)?));
                        state.events.var_set(result, u16::from(held + more <= u32::from(crate::core::MAX_COINS)))?;
                        return Ok(None);
                    }
                    // GetRandomSlotMachineId (field_specials.c 387-391): one of the 22 entries of sSlotMachineIndices by Random().
                    "GetRandomSlotMachineId" => {
                        let at = usize::from(state.rng.next16()) % crate::slots::MACHINE_INDICES.len();
                        state.events.var_set(result, u16::from(crate::slots::MACHINE_INDICES[at]))?;
                        return Ok(None);
                    }
                    // The berry powder vendor of Cerulean's House 5 (berry_powder.c 40-46, 77-88, 95-132): the POWDER window (the field draws
                    // it), and the powder the exchange asks for (VAR_0x8004) checked and taken.
                    "DisplayBerryPowderVendorMenu" | "PrintPlayerBerryPowderAmount" => return Ok(Some(Host::PowderBox(true))),
                    "RemoveBerryPowderVendorMenu" => return Ok(Some(Host::PowderBox(false))),
                    "Script_HasEnoughBerryPowder" => {
                        let cost = u32::from(state.events.var_get(0x8004)?);
                        state.events.var_set(result, u16::from(state.has_berry_powder(cost)))?;
                        return Ok(None);
                    }
                    "Script_TakeBerryPowder" => {
                        let cost = u32::from(state.events.var_get(0x8004)?);
                        // `special` takes it and answers nothing; `specialvar` is told whether it did.
                        let took = state.take_berry_powder(cost);
                        if destination.is_some() {
                            state.events.var_set(result, u16::from(took))?;
                        }
                        return Ok(None);
                    }
                    // The Route 5 Day Care man's specials and the Move Deleter's (day_care.rs; daycare.c, party_menu_specials.c): they read and
                    // change the save and fill the script's string buffers.
                    "IsThereMonInRoute5Daycare"
                    | "CountPartyNonEggMons"
                    | "CountPartyAliveNonEggMons_IgnoreVar0x8004Slot"
                    | "GetSelectedMonNicknameAndSpecies"
                    | "PutMonInRoute5Daycare"
                    | "GetNumLevelsGainedForRoute5DaycareMon"
                    | "GetCostToWithdrawRoute5DaycareMon"
                    | "IsEnoughForCostInVar0x8005"
                    | "SubtractMoneyFromVar0x8005"
                    | "IsSelectedMonEgg"
                    | "GetNumMovesSelectedMonHas"
                    | "BufferMoveDeleterNicknameAndMove"
                    | "MoveDeleterForgetMove" => {
                        if let Some(answer) = crate::day_care::special(&name, core, state, &mut self.strings)? {
                            state.events.var_set(result, answer)?;
                        }
                        return Ok(None);
                    }
                    // Four Island's Day Care (breeding.rs; daycare.c): the two kept Pokemon, the egg and the woman's words.
                    "GetDaycareState"
                    | "GetDaycarePokemonCount"
                    | "GetDaycareMonNicknames"
                    | "StoreSelectedPokemonInDaycare"
                    | "GetNumLevelsGainedFromDaycare"
                    | "GetDaycareCost"
                    | "DaycareMonReceivedMail"
                    | "RejectEggFromDayCare"
                    | "GiveEggFromDaycare" => {
                        if let Some(answer) = crate::breeding::special(&name, core, state, &mut self.strings)? {
                            state.events.var_set(result, answer)?;
                        }
                        return Ok(None);
                    }
                    // SetDaycareCompatibilityString (daycare.c 1338): gStringVar4 is the line of the pair's score; ShowFieldMessageStringVar4
                    // (field_specials.c 120) shows it as the script's message, in the place of an original text the script does not use after it.
                    "SetDaycareCompatibilityString" => {
                        self.string_var4 = Some(crate::breeding::compatibility_line(core, state));
                        return Ok(None);
                    }
                    "ShowFieldMessageStringVar4" if self.string_var4.is_some() => {
                        let at = data.label("DayCare_Text_Huh")?;
                        self.text_override = Some((at, self.string_var4.take().unwrap_or_default() + "$"));
                        return Ok(Some(Host::Message(at)));
                    }
                    // The Sevii story's specials (sevii_story.rs; field_specials.c, save_location.c): Lostelle's "Big guy", Selphy's wish and the
                    // party checks of her house and the Egg Gentleman's, the postgame flag Celio's link sets.
                    "BufferBigGuyOrBigGirlString"
                    | "DoesPlayerPartyContainSpecies"
                    | "PlayerPartyContainsSpeciesWithPlayerID"
                    | "SampleResortGorgeousMonAndReward"
                    | "SetPostgameFlags" => {
                        if let Some(answer) = crate::sevii_story::special(&name, core, state, &mut self.strings)? {
                            state.events.var_set(result, answer)?;
                        }
                        return Ok(None);
                    }
                    // CapeBrinkGetMoveToTeachLeadPokemon (field_specials.c 2219-2268): VAR_RESULT TRUE when a Pokemon can be taught; 0x8005 is the
                    // tutor number, 0x8006 the moves it knows, 0x8007 its slot; STR_VAR_2 is the move's name. FireRed original looks at the lead
                    // only; Modern at the whole party (SV-16, SV-17: State::cape_brink_offer).
                    "CapeBrinkGetMoveToTeachLeadPokemon" => {
                        let offer = state.cape_brink_offer(core);
                        if let Some((tutor, slot, known)) = offer {
                            state.events.var_set(0x8005, tutor as u16)?;
                            state.events.var_set(0x8006, known as u16)?;
                            state.events.var_set(0x8007, slot as u16)?;
                            let mv = core.tutor_move(tutor).ok_or("No Cape Brink move")?;
                            *self.strings.get_mut(1).ok_or("Invalid string buffer")? =
                                core.text.move_name(mv).map_or_else(|| crate::learn::move_label(core, mv), str::to_string);
                        } else {
                            state.events.var_set(0x8007, 0)?;
                        }
                        state.events.var_set(result, u16::from(offer.is_some()))?;
                        return Ok(None);
                    }
                    // HasLearnedAllMovesFromCapeBrinkTutor (field_specials.c 2269-2290): the move of tutor number 0x8005 is taught (its flag is set);
                    // TRUE when all three are.
                    "HasLearnedAllMovesFromCapeBrinkTutor" => {
                        let tutor = usize::from(state.events.var_get(0x8005)?);
                        let all = state.cape_brink_taught(tutor);
                        state.events.var_set(result, u16::from(all))?;
                        return Ok(None);
                    }
                    // CalculatePlayerPartyCount (pokemon.c): how many Pokemon the team holds.
                    // HasEnoughMonsForDoubleBattle (script_pokemon_util.c 91-108): GetMonsStateToDoubles in VAR_RESULT.
                    "HasEnoughMonsForDoubleBattle" => {
                        state.events.var_set(0x800d, mons_state_to_doubles(&state.party))?;
                        return Ok(None);
                    }
                    // ShowTrainerCantBattleSpeech (battle_setup.c): the third text of the trainer talked to.
                    "ShowTrainerCantBattleSpeech" => return Ok(Some(Host::Message(self.battle_not_enough_text))),
                    "CalculatePlayerPartyCount" => {
                        state.events.var_set(result, state.party.len() as u16)?;
                        return Ok(None);
                    }
                    // CreateEnemyEventMon (pokemon.c 6215): what `seteventmon` named (VAR_0x8004 the species, 0x8005 the level, 0x8006 the held
                    // item) is the Pokemon the battle that follows (StartLegendaryBattle) fights, as `setwildbattle` makes it.
                    "CreateEnemyEventMon" => {
                        let (species, level, item) = (state.events.var_get(0x8004)?, state.events.var_get(0x8005)?, state.events.var_get(0x8006)?);
                        self.wild = Some((species, u8::try_from(level).map_err(|_| format!("CreateEnemyEventMon: level {level}"))?, item));
                        return Ok(None);
                    }
                    _ => {}
                }
                return Ok(Some(Host::Special { name, destination }));
            }
            // ScrCmd_dowildbattle (scrcmd.c 1945-1950): StartScriptedWildBattle() (battle_setup.c 310-318) then ScriptContext_Stop();
            // the script is taken up again by the battle's return to the field (CB2_EndScriptedWildBattle, battle_setup.c 437-445).
            "dowildbattle" => return Ok(Some(Host::DoWildBattle)),
            // ScrCmd_setwildbattle (scrcmd.c 1935-1943): CreateScriptedWildMon(species, level, item), the operands as written.
            "setwildbattle" => {
                let species = self.half(data)?;
                let level = self.byte(data)?;
                let item = self.half(data)?;
                self.wild = Some((species, level, item));
            }
            "givemon" => {
                let species = self.value(data, state)?;
                let level = self.byte(data)?;
                let item = self.value(data, state)?;
                let _unk1 = self.word(data)?;
                let _unk2 = self.word(data)?;
                let _unk3 = self.byte(data)?;
                let mut mon = crate::core::Pokemon::create(
                    core,
                    &mut state.rng,
                    species,
                    level,
                    32,
                    None,
                    crate::core::OtId::Player,
                    state.trainer_id,
                )?;
                // MA-W (E-1c's gate): under MODERN BATTLES a gift takes Let's Go's list, and a move on it the engine
                // does not claim yet is owed, as for a wild one. FireRed's rules leave the gift as it was.
                if state.rules().split {
                    crate::encounter::owe_unclaimed_moves(core, &mut mon, true);
                }
                if item != 0 {
                    mon.held_item = item;
                }
                let personality = mon.personality;
                let res = match state.give_mon(core, mon)? {
                    crate::core::GiveMonResult::Party => {
                        state.pokedex.set_caught(species, personality)?;
                        0
                    }
                    crate::core::GiveMonResult::Pc { .. } => {
                        state.pokedex.set_caught(species, personality)?;
                        1
                    }
                    crate::core::GiveMonResult::Full => 2,
                };
                Self::result(state, res)?;
            }
            // ScrCmd_giveegg (scrcmd.c): ScriptGiveEgg(VarGet(species)), GiveMonToPlayer's answer in VAR_RESULT (sevii_story.rs).
            "giveegg" => {
                let species = self.value(data, state)?;
                let answer = crate::sevii_story::give_egg(core, state, species)?;
                Self::result(state, answer)?;
            }
            "bufferspeciesname" => {
                let i = self.byte(data)? as usize;
                let species = self.value(data, state)?;
                // gSpeciesNames (species_names.h): "MR. MIME", "FARFETCH'D", "NIDORAN" with its sign; the id's own name where the table has none.
                let name = match core.species_labels.get(&species) {
                    Some(label) => label.clone(),
                    None => core
                        .ids
                        .iter()
                        .find(|(k, v)| **v == species && k.starts_with("SPECIES_"))
                        .map(|(k, _)| k.strip_prefix("SPECIES_").unwrap_or(k).to_string())
                        .ok_or_else(|| format!("Unknown species {species}"))?,
                };
                *self.strings.get_mut(i).ok_or("Invalid string buffer")? = name;
            }
            "bufferleadmonspeciesname" => {
                let i = self.byte(data)? as usize;
                let species = state
                    .party
                    .first()
                    .map(|m| m.species)
                    .ok_or("Party empty")?;
                let name = core
                    .ids
                    .iter()
                    .find(|(k, v)| **v == species && k.starts_with("SPECIES_"))
                    .map(|(k, _)| k.strip_prefix("SPECIES_").unwrap_or(k))
                    .ok_or_else(|| format!("Unknown species {species}"))?;
                *self.strings.get_mut(i).ok_or("Invalid string buffer")? = name.into();
            }
            "buffernumberstring" => {
                let i = self.byte(data)? as usize;
                let num = self.value(data, state)?;
                *self.strings.get_mut(i).ok_or("Invalid string buffer")? = num.to_string();
            }
            // ScrCmd_warpteleport (scrcmd.c 778-790) and ScrCmd_warpspinenter (792-806): the same operands as `warp`; the teleport spins up out
            // of sight first (Task_TeleportWarp) and both come down spinning in the new map (FieldCB_TeleportWarpIn): warp_fx.rs.
            "warp" | "warpsilent" | "warpteleport" | "warpspinenter" => {
                let how = WarpHow::of(name);
                let group = self.byte(data)?;
                let num = self.byte(data)?;
                let warp_id = self.byte(data)?;
                let x = self.value(data, state)?;
                let y = self.value(data, state)?;
                return Ok(Some(Host::Warp {
                    map: [group, num],
                    warp_id,
                    x,
                    y,
                    how,
                }));
            }
            // ScrCmd_setholewarp / ScrCmd_setdivewarp (scrcmd.c 831-852): the fixed fall and dive maps, kept by the field (the globals of
            // overworld.c); the warp number and tile are ignored by FireRed's fall (it takes the player's own tile).
            "setholewarp" | "setdivewarp" => {
                let (group, num, _warp_id) = (self.byte(data)?, self.byte(data)?, self.byte(data)?);
                let (_x, _y) = (self.value(data, state)?, self.value(data, state)?);
                return Ok(Some(Host::FixedWarp { hole: name == "setholewarp", map: [group, num] }));
            }
            // ScrCmd_warphole (scrcmd.c 757-775): MAP_UNDEFINED (0xFF, 0xFF) falls to the map setholewarp fixed.
            "warphole" => {
                let (group, num) = (self.byte(data)?, self.byte(data)?);
                return Ok(Some(Host::HoleWarp { map: if (group, num) == (0xFF, 0xFF) { None } else { Some([group, num]) } }));
            }
            // ScrCmd_addpcitem / ScrCmd_checkpcitem (scrcmd.c, item.c AddPCItem 385, CheckPCHasItem): the PC's own storage; VAR_RESULT is 1 when
            // the item went in (the stack holds up to 999, or a free slot), or when the PC holds that many.
            "addpcitem" | "checkpcitem" => {
                let item = self.value(data, state)?;
                let quantity = self.value(data, state)?;
                let result = if name == "addpcitem" { state.pc_add(item, quantity) } else { state.pc_has(item, quantity) };
                Self::result(state, u16::from(result))?;
            }
            // ScrCmd_setberrytree (scrcmd.c 1257-1268): FireRed has no berry trees here: the body is commented out, nothing happens. The three
            // operand bytes the macro writes are read so the next command is the next command.
            "setberrytree" => {
                for _ in 0..3 {
                    self.byte(data)?;
                }
            }
            // ScrCmd_addelevmenuitem and ScrCmd_showelevmenu (scrcmd.c): FireRed's bodies are commented out (FRLG: nop); only the operands are read.
            "addelevmenuitem" => {
                self.byte(data)?;
                for _ in 0..3 {
                    self.half(data)?;
                }
            }
            "showelevmenu" => {}
            // ScrCmd_setmonmetlocation (scrcmd.c 1597-1606): the party slot (a variable's value) and the place (a byte); a slot past the party is
            // left alone (`partyIndex < PARTY_SIZE`, and SetMonData on an empty slot changes nothing). The game keeps a Pokemon's place by its
            // map section's name: the byte is its place in FireRed's MAPSEC enum, or one of the three special values (constants/region_map_sections.h).
            "setmonmetlocation" => {
                let slot = usize::from(self.value(data, state)?);
                let location = usize::from(self.byte(data)?);
                if let Some(mon) = state.party.get_mut(slot) {
                    mon.met_place = Some(
                        match location {
                            0xFD => "METLOC_SPECIAL_EGG".to_string(),
                            0xFE => "METLOC_IN_GAME_TRADE".to_string(),
                            0xFF => "METLOC_FATEFUL_ENCOUNTER".to_string(),
                            n if n == data.map_sections.len() => "MAPSEC_NONE".to_string(),
                            n => data.map_sections.get(n).cloned().ok_or_else(|| format!("setmonmetlocation: no map section numbered {n}"))?,
                        },
                    );
                }
            }
            // ScrCmd_gotobeatenscript (scrcmd.c 1589-1593): the script the continue-script battle named (sTrainerABattleScriptRetAddr); the
            // engine keeps it in `post_battle_pc` for a battle not yet won, as `gotopostbattlescript` keeps the one after the command.
            "gotobeatenscript" => {
                self.pc = self.post_battle_pc.take();
            }
            // ScrCmd_messageautoscroll (scrcmd.c 1275-1284): the text, scrolled by itself; shown as `message` is.
            "messageautoscroll" => {
                let address = self.word(data)?;
                let address = if address == 0 { self.locals[0] } else { address };
                return Ok(Some(Host::Message(address)));
            }
            // ScrCmd_braillemessage (scrcmd.c 1558-1568): the dialogue frame, the text in the braille font; the script then waits for its button
            // (`waitbuttonpress`, or EventScript_BrailleCursorWaitButton) as it was written to. A null pointer reads the script's own text (`data[0]`).
            "braillemessage" => {
                let address = self.word(data)?;
                let address = if address == 0 { self.locals[0] } else { address };
                return Ok(Some(Host::BrailleMessage(address)));
            }
            // ScrCmd_getbraillestringwidth (scrcmd.c 1570-1578): VAR_0x8004 is the width of the text in the braille font.
            "getbraillestringwidth" => {
                let address = self.word(data)?;
                let address = if address == 0 { self.locals[0] } else { address };
                return Ok(Some(Host::BrailleWidth(address)));
            }
            // ScrCmd_trywondercardscript (scrcmd.c): a wonder card's script when the save holds a valid one (the RAM script); this game has none,
            // so the script goes on, as FireRed's does with none.
            "trywondercardscript" => {}
            // ScrCmd_setwarp: only the destination is set; the warp itself comes when the script is over.
            "setwarp" => {
                let (group, num, _warp_id) = (self.byte(data)?, self.byte(data)?, self.byte(data)?);
                let (x, y) = (self.value(data, state)?, self.value(data, state)?);
                self.set_warp = Some(([group, num], x, y));
            }
            // ScrCmd_setescapewarp (scrcmd.c 855-865): the escape warp the ESCAPE ROPE and DIG take, set by the map (Berry Forest's).
            "setescapewarp" => {
                let (group, num, _warp_id) = (self.byte(data)?, self.byte(data)?, self.byte(data)?);
                let (x, y) = (self.value(data, state)?, self.value(data, state)?);
                return Ok(Some(Host::EscapeWarp { map: [group, num], x, y }));
            }
            "setdynamicwarp" => {
                let (group, num, _warp_id) = (self.byte(data)?, self.byte(data)?, self.byte(data)?);
                let (x, y) = (self.value(data, state)?, self.value(data, state)?);
                return Ok(Some(Host::DynamicWarp { map: [group, num], x, y }));
            }
            "opendoor" | "closedoor" => {
                let x = self.value(data, state)?;
                let y = self.value(data, state)?;
                return Ok(Some(Host::Door {
                    open: name == "opendoor",
                    x,
                    y,
                }));
            }
            "waitdooranim" => {}
            "setdooropen" | "setdoorclosed" => {
                let _x = self.value(data, state)?;
                let _y = self.value(data, state)?;
            }
            "showmonpic" => {
                let species = self.value(data, state)?;
                let x = self.byte(data)?;
                let y = self.byte(data)?;
                return Ok(Some(Host::ShowMonPic { species, x, y }));
            }
            "hidemonpic" => {
                return Ok(Some(Host::HideMonPic));
            }
            // The music a script asks for and the screen's fades (scrcmd.c 626-640, 920-985): the field carries them out
            // (script_music.rs); the two that FireRed makes the script wait for come back as a wait.
            "playbgm" => {
                let song = self.half(data)?;
                let save = self.byte(data)? != 0;
                return Ok(Some(Host::Music(MusicCmd::Play { song, save })));
            }
            "savebgm" => return Ok(Some(Host::Music(MusicCmd::Save(self.half(data)?)))),
            "fadedefaultbgm" => return Ok(Some(Host::Music(MusicCmd::FadeDefault))),
            "fadenewbgm" => return Ok(Some(Host::Music(MusicCmd::FadeNew(self.half(data)?)))),
            "fadeoutbgm" => return Ok(Some(Host::Music(MusicCmd::FadeOut(self.byte(data)?)))),
            "fadeinbgm" => return Ok(Some(Host::Music(MusicCmd::FadeIn(self.byte(data)?)))),
            "fadescreen" => return Ok(Some(Host::FadeScreen { mode: self.byte(data)?, delay: 0 })),
            "fadescreenspeed" => {
                let mode = self.byte(data)?;
                let delay = self.byte(data)? as i8;
                return Ok(Some(Host::FadeScreen { mode, delay }));
            }
            "trainerbattle" => {
                let mode = self.byte(data)?;
                let trainer = self.half(data)?;
                let flags = self.half(data)?;
                self.battle_mode = mode;
                match mode {
                    9 => {
                        self.battle_defeat_text = self.word(data)?;
                        self.battle_victory_text = self.word(data)?;
                        self.battle_trainer = trainer;
                        self.battle_flags = flags;
                        self.post_battle_pc = self.pc;
                        self.pc = Some(data.label("EventScript_DoNoIntroTrainerBattle")?);
                    }
                    // trainerbattle_single (asm/macros/event.inc 739-747): the intro text, then the loss text. Mode 4,
                    // trainerbattle_double (749-759), carries the intro, the loss text and the text for a player without
                    // two usable Pokemon (battle_setup.c sDoubleBattleParams); FireRed's script does the rest.
                    0 | 4 => {
                        let intro = self.word(data)?;
                        self.battle_intro = if state.events.flag_get(0x500 + trainer) { 0 } else { intro };
                        self.intro_stage = 0;
                        self.battle_defeat_text = self.word(data)?;
                        self.battle_not_enough_text = if mode == 4 { self.word(data)? } else { 0 };
                        self.battle_victory_text = 0;
                        self.battle_trainer = trainer;
                        self.battle_flags = flags;
                        self.post_battle_pc = self.pc;
                        self.pc = Some(data.label(Self::battle_script(mode, state.events.flag_get(0x500 + trainer)))?);
                    }
                    // trainerbattle_no_intro (asm/macros/event.inc 772-774): no intro, the loss text only, then the
                    // battle as mode 0's (battle_setup.c TRAINER_BATTLE_SINGLE_NO_INTRO_TEXT).
                    3 => {
                        self.battle_defeat_text = self.word(data)?;
                        self.battle_victory_text = 0;
                        self.battle_trainer = trainer;
                        self.battle_flags = flags;
                        self.post_battle_pc = self.pc;
                        self.pc = Some(data.label("EventScript_DoNoIntroTrainerBattle")?);
                    }
                    1 | 2 => {
                        let intro = self.word(data)?;
                        self.battle_intro = if state.events.flag_get(0x500 + trainer) { 0 } else { intro };
                        self.intro_stage = 0;
                        self.battle_defeat_text = self.word(data)?;
                        self.battle_victory_text = 0;
                        let post = self.word(data)?;
                        self.battle_trainer = trainer;
                        self.battle_flags = flags;
                        let fought = state.events.flag_get(0x500 + trainer);
                        // Won: the script the command names (gotobeatenscript). Already fought: the script goes on
                        // after the command (gotopostbattlescript: sTrainerBattleEndScript is the return address).
                        self.post_battle_pc = if fought { self.pc } else { Some(post) };
                        self.pc = Some(data.label(Self::battle_script(mode, fought))?);
                    }
                    // trainerbattle_rematch (mode 5, asm/macros/event.inc 761-763) and its double (mode 7, 765-768): the trainer's
                    // number is replaced by the rematch team's (BattleSetup_ConfigureTrainerBattle: GetRematchTrainerId), then FireRed's
                    // own EventScript_TryDoRematchBattle or EventScript_TryDoDoubleRematchBattle runs. The script goes on after the
                    // command (gotopostbattlescript) when the trainer is not ready for a rematch.
                    5 | 7 => {
                        self.battle_intro = self.word(data)?;
                        self.intro_stage = 0;
                        self.battle_defeat_text = self.word(data)?;
                        self.battle_not_enough_text = if mode == 7 { self.word(data)? } else { 0 };
                        self.battle_victory_text = 0;
                        self.battle_trainer = crate::vs_seeker::team(&core.rematches, trainer, &|t| state.events.flag_get(crate::vs_seeker::TRAINER_FLAGS_START + t), &|f| state.events.flag_get(f));
                        self.battle_flags = flags;
                        self.post_battle_pc = self.pc;
                        self.pc = Some(data.label(if mode == 5 { "EventScript_TryDoRematchBattle" } else { "EventScript_TryDoDoubleRematchBattle" })?);
                    }
                    // 0.25.0 MT-4: the duel with the Master Trainer of the kind in VAR_0x8004 (own_scenes.rs `masterbattle`): no intro, no text,
                    // no trainer flag (the Book keeps the wins), the script goes on after the battle with VAR_RESULT 1 (won) or 0.
                    crate::master_trainers::DUEL_MODE => {
                        let kind = state.events.var_get(0x8004)?;
                        self.battle_defeat_text = 0;
                        self.battle_victory_text = 0;
                        self.battle_trainer = crate::master_trainers::trainer_number(kind);
                        self.battle_flags = 0;
                        self.post_battle_pc = self.pc;
                        self.pc = Some(data.label("EventScript_DoNoIntroTrainerBattle")?);
                    }
                    _ => return Err(format!("Unported trainer battle mode {mode}")),
                }
                // A trainer not yet beaten turns to the player as he is spoken to: FireRed's EventScript_TryDoNormalTrainerBattle runs
                // `faceplayer` after `lock` (trainer_battle.inc), whichever way the player stands: he is held where he is, then faces the player. (This engine reaches his intro through
                // EventScript_DoNoIntroTrainerBattle, which has no `faceplayer`, so the turn is made here. A trainer already beaten
                // goes through TryDoNormalTrainerBattle itself, which faces him.)
                if matches!(mode, 0..=2) && !state.events.flag_get(0x500 + trainer) {
                    self.face_pending = true;
                    return Ok(Some(Host::Lock(false)));
                }
            }
            "dotrainerbattle" => {
                return Ok(Some(self.battle_host(at)));
            }
            // ScrCmd_bufferboxname (scrcmd.c 1725-1732): the box's name (a variable's box) into a string.
            "bufferboxname" => {
                let i = self.byte(data)? as usize;
                let box_id = usize::from(self.value(data, state)?);
                let name = state.storage.name(box_id).to_string();
                *self.strings.get_mut(i).ok_or("Invalid string buffer")? = name;
            }
            // ScrCmd_erasebox (scrcmd.c 1494-1503): its four bytes read, nothing else; FireRed's own body is commented
            // out.
            "erasebox" => {
                for _ in 0..4 {
                    self.byte(data)?;
                }
            }
            "gotopostbattlescript" => {
                self.pc = self.post_battle_pc.take();
            }
            _ => return Err(format!("Unported original command {handler}")),
        }
        Ok(None)
    }
}

/// S-7 pick-ups: the specials of FireRed's item scripts (data/scripts/obtain_item.inc), one place for the field and the
/// tests. BufferTMHMMoveName (field_specials.c 2056-2066): for a TM or HM in VAR_0x8004 its move's name in the first
/// string, TRUE; else FALSE. SetHiddenItemFlag (field_specials.c 158-161): the flag in VAR_0x8004 set. None: another.
pub fn item_special(name: &str, destination: Option<u16>, strings: &mut [String; 3], core: &CoreData, state: &mut State) -> Option<Result<(), String>> {
    match name {
        "BufferTMHMMoveName" => Some((|| {
            let item = state.events.var_get(0x8004)?;
            let move_name = core.tm_hm_move(item).and_then(|m| core.text.move_name(m));
            if let Some(n) = move_name {
                strings[0] = n.to_string();
            }
            state.events.var_set(destination.unwrap_or(0x800d), u16::from(move_name.is_some())).map(|_| ())
        })()),
        "SetHiddenItemFlag" => Some(state.events.var_get(0x8004).map(|flag| {
            state.events.flag_set(flag);
        })),
        _ => None,
    }
}

/// A hidden item pressed (field_control_avatar.c 500-502): VAR_0x8005 its item, VAR_0x8004 its flag, VAR_0x8006 how
/// many, as EventScript_HiddenItemScript reads them. Its item ITEM_NONE is coins (the script's own branch).
pub fn hidden_item_vars(h: &crate::HiddenItem, core: &CoreData, state: &mut State) -> Result<(), String> {
    let item = *core.ids.get(&h.item).ok_or_else(|| format!("Unknown hidden item {}", h.item))?;
    state.events.var_set(0x8005, item)?;
    state.events.var_set(0x8004, h.flag)?;
    state.events.var_set(0x8006, h.quantity)?;
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::core::State;

    /// Presses a Mansion statue's YES on the floor whose switch flag is `floor`; the cells its script set.
    pub(crate) fn press_statue(data: &Data, state: &mut State, statue: &str, floor: Option<u16>) -> Vec<crate::Cell> {
        let core = crate::core::Data::source();
        let mut vm = Vm::start(data, statue).unwrap();
        vm.switch_flag = floor;
        let mut cells = vec![];
        for _ in 0..200 {
            match vm.run(data, &core, state, 64).unwrap_or_else(|e| panic!("{statue}: {e}")) {
                Step::Host(Host::SetMetatile { x, y, .. }) => cells.push(crate::Cell(i32::from(x), i32::from(y))),
                Step::Host(_) => {
                    state.events.var_set(0x800d, 1).unwrap();
                }
                Step::End => return cells,
                Step::Budget => {}
            }
        }
        panic!("{statue}: no end");
    }

    /// Let's Go's rule: a statue turns the shutters of its own floor, whatever the other floors stand at.
    #[test]
    fn a_mansion_statue_flips_its_own_floor_only() {
        let data = Data::source();
        let floors = ["pokemon_mansion_1f", "pokemon_mansion_2f", "pokemon_mansion_3f", "pokemon_mansion_b1f"];
        let flag = |f: &str| crate::world_layer::mansion_switch_flag(f).unwrap();
        for (at, floor) in floors.iter().enumerate() {
            let statue = format!("PokemonMansion_{}_EventScript_Statue", floor.rsplit('_').next().unwrap().to_uppercase());
            let mut state = State::new(&crate::core::Data::source(), 42, 1234);
            for pressed in [true, false] {
                press_statue(&data, &mut state, &statue, Some(flag(floor)));
                let set: Vec<bool> = floors.iter().map(|f| state.events.flag_get(flag(f))).collect();
                assert_eq!(set, (0..floors.len()).map(|i| pressed && i == at).collect::<Vec<_>>(), "{floor}");
            }
        }
        // FireRed's own house keeps its one flag.
        let mut state = State::new(&crate::core::Data::source(), 42, 1234);
        press_statue(&data, &mut state, "PokemonMansion_3F_EventScript_Statue", None);
        assert!(state.events.flag_get(crate::world_layer::MANSION_SWITCH));
    }

    /// The Team Rocket man on the bridge after Nugget Bridge (Route24_EventScript_Rocket*), run whole through the script runner.
    #[test]
    fn route24_rocket_trace() {
        let field = Data::source();
        let core = crate::core::Data::source();
        for label in ["Route24_EventScript_RocketTriggerRight", "Route24_EventScript_RocketTriggerLeft", "Route24_EventScript_Rocket"] {
            let mut state = State::new(&core, 42, 1234);
            let mut vm = Vm::start(&field, label).unwrap();
            let mut trace = Vec::new();
            for _ in 0..512 {
                match vm.run(&field, &core, &mut state, 64) {
                    Ok(Step::End) => {
                        trace.push("END".to_string());
                        break;
                    }
                    Ok(Step::Host(h)) => {
                        if matches!(h, Host::Choice(_)) {
                            state.events.var_set(0x800D, 1).unwrap();
                        }
                        if let Host::Special { destination, .. } = &h {
                            state.events.var_set(destination.unwrap_or(0x800D), 0).unwrap();
                        }
                        trace.push(format!("{h:?}"));
                    }
                    Ok(Step::Budget) => {}
                    Err(e) => {
                        trace.push(format!("ERROR {e}"));
                        break;
                    }
                }
            }
            eprintln!("== {label}
{}", trace.join("
"));
        }
    }

    /// `setweather` only says which weather (SetSavedWeather); the field's weather changes with `doweather` (DoCurrentWeather), not before.
    #[test]
    fn setweather_waits_for_doweather() {
        let field = Data::source();
        let core = crate::core::Data::source();
        let mut state = State::new(&core, 42, 1234);
        let mut vm = Vm::start(&field, "NavelRock_Summit_EventScript_HoOh").unwrap();
        let (mut saved_unapplied, mut applied) = (false, false);
        for _ in 0..4096 {
            match vm.run(&field, &core, &mut state, 1) {
                Ok(Step::End) => break,
                Ok(_) => {}
                Err(e) => panic!("{e}"),
            }
            saved_unapplied |= state.weather_next == Some(0) && state.weather.is_none();
            applied |= state.weather == Some(0);
        }
        assert!(saved_unapplied, "setweather 0 alone changes nothing");
        assert!(applied, "doweather puts it into force");
    }

    #[test]
    fn starter_choice_script_gives_mon_and_buffers_species() {
        let field = Data::source();
        let core = crate::core::Data::source();
        // (starter_num, player_species, rival_species, rival_ball, expected_rival_name)
        let choices = [
            (0u16, 1u16, 4u16, 7u16, "CHARMANDER"),
            (1u16, 7u16, 1u16, 5u16, "BULBASAUR"),
            (2u16, 4u16, 7u16, 6u16, "SQUIRTLE"),
        ];
        for (num, player_species, rival_species, rival_ball, expected_rival_name) in choices {
            let mut state = State::new(&core, 42, 1234);
            state.events.var_set(0x4001, num).unwrap();
            state.events.var_set(0x4002, player_species).unwrap();
            state.events.var_set(0x4003, rival_species).unwrap();
            state.events.var_set(0x4004, rival_ball).unwrap();
            let mut vm = Vm::start(
                &field,
                "PalletTown_ProfessorOaksLab_EventScript_ChoseStarter",
            )
            .unwrap();
            for _ in 0..128 {
                match vm.run(&field, &core, &mut state, 32).unwrap() {
                    Step::End => break,
                    _ => {}
                }
            }
            assert_eq!(state.party.len(), 1);
            assert_eq!(state.party[0].species, player_species);
            assert_eq!(state.party[0].level, 5);
            assert!(!state.party[0].moves.is_empty());
            assert!(state.pokedex.seen(player_species));
            assert!(state.pokedex.caught(player_species));
            assert_eq!(vm.strings[0], expected_rival_name);
            assert!(state.events.flag_get(0x828)); // FLAG_SYS_POKEMON_GET
        }
    }

    /// The berry powder vendor of Cerulean (berry_powder.c; the specials the coverage test listed): the exchange script through the
    /// runner. Without the powder the item's price asks for, he says so and the BAG is as it was; with it the item is in the BAG, the
    /// powder is taken, the POWDER window is told to show the new amount, and "no more" closes it.
    #[test]
    fn the_vendor_takes_berry_powder_for_an_item() {
        let (field, core) = (Data::source(), CoreData::source());
        let potion = core.ids["ITEM_POTION"];
        let run = |powder: u32| {
            let mut state = State::new(&core, 42, 1234);
            state.give_berry_powder(powder);
            state.events.var_set(0x8008, potion).unwrap();
            state.events.var_set(0x8009, 50).unwrap();
            let mut vm = Vm::start(&field, "CeruleanCity_House5_EventScript_ExchangePowderForItem").unwrap();
            let (mut asked, mut boxes, mut ended) = (0, Vec::new(), false);
            for _ in 0..64 {
                match vm.run(&field, &core, &mut state, 64).unwrap() {
                    Step::End => {
                        ended = true;
                        break;
                    }
                    // YES to the exchange, NO to "trade more".
                    Step::Host(Host::Choice(Request::YesNo { .. })) => {
                        asked += 1;
                        state.events.var_set(0x800D, u16::from(asked == 1)).unwrap();
                    }
                    Step::Host(Host::PowderBox(shown)) => boxes.push(shown),
                    // Not enough powder: he goes back to the list of things to choose.
                    Step::Host(Host::Choice(_)) => break,
                    Step::Host(Host::Special { name, destination }) => {
                        let mut strings = vm.strings.clone();
                        item_special(&name, destination, &mut strings, &core, &mut state).unwrap().unwrap();
                        vm.strings = strings;
                    }
                    _ => {}
                }
            }
            (state.berry_powder, held(&core, &state, "ITEM_POTION"), boxes, ended)
        };
        let (powder, potions, _, ended) = run(40);
        assert_eq!((powder, potions, ended), (40, 0, false), "40 is not enough for 50: nothing taken, nothing given, he asks again what you want");
        let (powder, potions, boxes, ended) = run(120);
        assert_eq!((powder, potions, ended), (70, 1, true));
        assert_eq!(boxes, [true, false], "the new amount, then the window goes");
    }

    /// Talks to Oak's aide on Route 15 to the end of his script, answering YES: the texts shown (their addresses), the
    /// script's string buffers, and the text the script put in place of one.
    fn talk_to_aide(field: &Data, core: &crate::core::Data, state: &mut State) -> (Vec<u32>, [String; 3], Option<(u32, String)>) {
        talk_to_aide_at(field, core, state, "Route15_WestEntrance_2F_EventScript_Aide")
    }
    /// The same for any of Oak's aides, by his script's label.
    fn talk_to_aide_at(field: &Data, core: &crate::core::Data, state: &mut State, label: &str) -> (Vec<u32>, [String; 3], Option<(u32, String)>) {
        talk_to(label, field, core, state)
    }
    /// Runs the script at `label` to its end, answering YES (and the first row of a list): see `talk_to_aide`.
    fn talk_to(label: &str, field: &Data, core: &crate::core::Data, state: &mut State) -> (Vec<u32>, [String; 3], Option<(u32, String)>) {
        let mut vm = Vm::start(field, label).unwrap();
        let mut shown = Vec::new();
        for _ in 0..256 {
            match vm.run(field, core, state, 64).unwrap() {
                Step::End => break,
                Step::Host(Host::Message(a)) => shown.push(a),
                Step::Host(Host::Choice(Request::YesNo { .. })) => {
                    state.events.var_set(0x800D, 1).unwrap(); // VAR_RESULT: YES
                }
                // The nurse's YES / NO is a list whose first row is YES.
                Step::Host(Host::Choice(Request::Multichoice { .. })) => {
                    state.events.var_set(0x800D, 0).unwrap();
                }
                // As the field runs it (field_screen.rs): the Kanto counts into VAR_0x8005 and VAR_0x8006.
                Step::Host(Host::Special { name, destination }) if name == "GetPokedexCount" => {
                    let (seen, caught) = (state.pokedex.count(false, false), state.pokedex.count(true, false));
                    state.events.var_set(0x8005, seen).unwrap();
                    state.events.var_set(0x8006, caught).unwrap();
                    state.events.var_set(destination.unwrap_or(0x800D), 0).unwrap();
                }
                _ => {}
            }
        }
        (shown, vm.strings.clone(), vm.text_override.clone())
    }

    /// D-297 ES-4, ES-5 (A-149): under the EXP. SHARE row ON the aide hands a LUCKY EGG, his lines naming it and his last
    /// line the LUCKY EGG's own description, and never an EXP. SHARE; switched OFF after it, he hands the EXP. SHARE once
    /// (also when the LUCKY EGG was sold), and not twice; switched ON again nothing more. Under OFF from the start his
    /// script and lines are FireRed's: the EXP. SHARE, its name, his own last line, nothing put in place.
    #[test]
    pub(crate) fn oaks_aide_by_the_exp_share_row() {
        let field = Data::source();
        let core = crate::core::Data::source();
        let (share, egg) = (core.ids["ITEM_EXP_SHARE"], core.ids["ITEM_LUCKY_EGG"]);
        let egg_flag = crate::game_flags::id(crate::game_flags::LUCKY_EGG_FROM_OAKS_AIDE);
        let explain = field.labels["Route15_WestEntrance_2F_Text_ExplainExpShare"];
        let fresh = |rules: crate::core::Rules| {
            let mut state = State::new(&core, 42, 1234);
            state.rules = Some(rules);
            for kind in 1..=60u16 {
                state.pokedex.set_caught(kind, 1).unwrap();
            }
            state
        };
        let count = |state: &State, item: u16| (1..=3u16).filter(|n| state.bag.has(&core, item, *n)).count();
        // ON: the LUCKY EGG.
        let mut state = fresh(crate::core::Rules::modern());
        let (shown, strings, put) = talk_to_aide(&field, &core, &mut state);
        assert_eq!((count(&state, egg), count(&state, share)), (1, 0));
        assert!(state.events.flag_get(egg_flag) && !state.events.flag_get(FLAG_GOT_EXP_SHARE_FROM_OAKS_AIDE));
        assert_eq!(strings[1], "LUCKY EGG", "his lines name it");
        let description = core.items[&egg].fields["description_english"].as_str().unwrap();
        let (at, text) = put.expect("his last line in place");
        assert_eq!((at, text.replace("\\p", "\\n")), (explain, format!("{description}$")), "FireRed's description, no word changed");
        assert!(shown.contains(&explain));
        // ON again: nothing more.
        talk_to_aide(&field, &core, &mut state);
        assert_eq!((count(&state, egg), count(&state, share)), (1, 0));
        // OFF after the LUCKY EGG, which was sold: the EXP. SHARE, once.
        assert!(state.bag.remove(&core, egg, 1));
        state.rules = Some(crate::core::Rules::firered());
        talk_to_aide(&field, &core, &mut state);
        assert_eq!(count(&state, share), 1);
        assert!(state.events.flag_get(FLAG_GOT_EXP_SHARE_FROM_OAKS_AIDE));
        talk_to_aide(&field, &core, &mut state);
        assert_eq!(count(&state, share), 1, "not twice");
        // ON again: nothing more; the owned EXP. SHARE stays.
        state.rules = Some(crate::core::Rules::modern());
        talk_to_aide(&field, &core, &mut state);
        assert_eq!((count(&state, egg), count(&state, share)), (0, 1));
        // OFF from the start: FireRed's script and lines.
        let mut off = fresh(crate::core::Rules::firered());
        let (shown, strings, put) = talk_to_aide(&field, &core, &mut off);
        assert_eq!((count(&off, egg), count(&off, share)), (0, 1));
        assert!(!off.events.flag_get(egg_flag));
        assert_eq!(strings[1], "EXP. SHARE");
        assert_eq!(put, None);
        assert!(shown.contains(&explain));
        // Then switched ON: nothing more (his EXP. SHARE counts as the reward handed).
        off.rules = Some(crate::core::Rules::modern());
        talk_to_aide(&field, &core, &mut off);
        assert_eq!((count(&off, egg), count(&off, share)), (0, 1), "OFF to ON: nothing more");
        let mut on = fresh(crate::core::Rules::modern());
        let (shown_on, _, _) = talk_to_aide(&field, &core, &mut on);
        assert_eq!(shown_on, shown, "the same lines in the same order; under ON only the name and the last line's words differ");
    }

    /// OAK's AIDEs (data/scripts/aide.inc and each route's own script, run as FireRed wrote them, under both presets): the one who asks for
    /// 10 seen on Route 2 (HM05), 20 owned on Route 10 (EVERSTONE), 30 on Route 11 (ITEMFINDER) and 40 on Route 16 (AMULET COIN) gives
    /// nothing for one fewer than he asks, gives his gift for the number itself, and gives it once.
    #[test]
    fn oaks_aides_give_their_gifts_for_the_counts_they_ask() {
        let field = Data::source();
        let core = crate::core::Data::source();
        for (label, item, needs) in [
            ("Route2_EastBuilding_EventScript_Aide", "ITEM_HM05", 10u16),
            ("Route10_PokemonCenter_1F_EventScript_Aide", "ITEM_EVERSTONE", 20),
            ("Route11_EastEntrance_2F_EventScript_Aide", "ITEM_ITEMFINDER", 30),
            ("Route16_NorthEntrance_2F_EventScript_Aide", "ITEM_AMULET_COIN", 40),
        ] {
            for rules in [crate::core::Rules::firered(), crate::core::Rules::modern()] {
                let item = core.ids[item];
                let mut state = State::new(&core, 42, 1234);
                state.rules = Some(rules);
                let held = |state: &State| (1..=3u16).filter(|n| state.bag.has(&core, item, *n)).count();
                for kind in 1..needs {
                    state.pokedex.set_caught(kind, 1).unwrap();
                }
                talk_to_aide_at(&field, &core, &mut state, label);
                assert_eq!(held(&state), 0, "{label}: one fewer than {needs} gets nothing");
                state.pokedex.set_caught(needs, 1).unwrap();
                talk_to_aide_at(&field, &core, &mut state, label);
                assert_eq!(held(&state), 1, "{label}: {needs} gets his gift");
                talk_to_aide_at(&field, &core, &mut state, label);
                assert_eq!(held(&state), 1, "{label}: once");
            }
        }
    }

    /// JE-2 (the player's start: talking to OAK's aide in the Route 11 gate): under Modern one line follows his own about the
    /// ITEMFINDER and the JUDGE is the player's, on the talk that gives the ITEMFINDER and on a later one for a save already past him;
    /// under FireRed original his lines are FireRed's and nothing is given.
    #[test]
    pub(crate) fn oaks_aide_on_route_11_gives_the_judge_under_modern_only() {
        let field = Data::source();
        let core = crate::core::Data::source();
        let judge = crate::game_flags::id(crate::game_flags::JUDGE_FROM_OAKS_AIDE);
        let explain = field.labels["Route11_EastEntrance_2F_Text_ExplainItemfinder"];
        let aide = "Route11_EastEntrance_2F_EventScript_Aide";
        let fresh = |rules: crate::core::Rules| {
            let mut state = State::new(&core, 42, 1234);
            state.rules = Some(rules);
            for kind in 1..=60u16 {
                state.pokedex.set_caught(kind, 1).unwrap();
            }
            state
        };
        let mut state = fresh(crate::core::Rules::modern());
        let (shown, _, put) = talk_to(aide, &field, &core, &mut state);
        assert!(shown.contains(&explain) && state.events.flag_get(judge));
        let own = field.text(explain).unwrap().trim_end_matches('$');
        assert_eq!(put, Some((explain, format!("{own}\\p{}$", crate::judge::AIDE_LINE))), "FireRed's own words first, then the one line");
        assert!(crate::judge::unlocked(&state));
        // A save already past him: ITEMFINDER's flag set, the JUDGE not yet; the next talk gives it.
        let mut past = fresh(crate::core::Rules::modern());
        past.events.flag_set(0x252); // FLAG_GOT_ITEMFINDER
        assert!(!crate::judge::unlocked(&past));
        talk_to(aide, &field, &core, &mut past);
        assert!(crate::judge::unlocked(&past));
        // FireRed original: no line, no JUDGE, even with the ITEMFINDER given.
        let mut off = fresh(crate::core::Rules::firered());
        let (shown, _, put) = talk_to(aide, &field, &core, &mut off);
        assert!(shown.contains(&explain) && put.is_none() && !off.events.flag_get(judge) && !crate::judge::unlocked(&off));
    }

    /// JE-6: under Modern the Center nurse says a team member may be infected with POKeRUS before she takes the team; never when
    /// none has it now, and never under FireRed original (FireRed's nurse says nothing of it).
    #[test]
    pub(crate) fn the_nurse_warns_of_pokerus_under_modern_only() {
        let field = Data::source();
        let core = crate::core::Data::source();
        let takes = field.labels["Text_TakeYourPkmnForFewSeconds"];
        let nurse = "EventScript_PkmnCenterNurse";
        let team = |rules: crate::core::Rules, byte: u8| {
            let mut state = State::new(&core, 42, 1234);
            state.rules = Some(rules);
            let mut mon = crate::core::Pokemon::create(&core, &mut state.rng.clone(), core.ids["SPECIES_PIDGEY"], 10, 15, Some(1), crate::core::OtId::Player, 1).unwrap();
            mon.pokerus = byte;
            state.party.push(mon);
            state
        };
        let mut sick = team(crate::core::Rules::modern(), 0x21);
        let (shown, _, put) = talk_to(nurse, &field, &core, &mut sick);
        assert!(shown.contains(&takes));
        let own = field.text(takes).unwrap();
        assert_eq!(put, Some((takes, format!("{}{own}", crate::pokerus::NURSE_LINE))));
        for (rules, byte) in [(crate::core::Rules::modern(), 0), (crate::core::Rules::modern(), 0x20), (crate::core::Rules::firered(), 0x21)] {
            let mut state = team(rules, byte);
            assert_eq!(talk_to(nurse, &field, &core, &mut state).2, None);
        }
    }

    #[test]
    fn early_rival_battle_preserves_source_mode_and_flags() {
        let field = Data::source();
        let core = crate::core::Data::source();
        let mut state = State::new(&core, 42, 1234);
        let mut vm = Vm::start(
            &field,
            "PalletTown_ProfessorOaksLab_EventScript_RivalBattleSquirtle",
        )
        .unwrap();
        for _ in 0..32 {
            if let Step::Host(Host::TrainerBattle {
                mode,
                trainer,
                flags,
            }) = vm.run(&field, &core, &mut state, 32).unwrap()
            {
                assert_eq!(mode, 9); // TRAINER_BATTLE_EARLY_RIVAL
                assert_eq!(trainer, 326); // TRAINER_RIVAL_OAKS_LAB_SQUIRTLE
                assert_eq!(flags, 3); // RIVAL_BATTLE_TUTORIAL
                return;
            }
        }
        panic!("Rival script did not reach dotrainerbattle");
    }

    /// ScrCmd_playmoncry reads its species and its mode through VarGet: a script that passes a variable for each (as
    /// FireRed's do for the species, and may for the mode) gets the variables' values.
    #[test]
    fn playmoncry_reads_its_species_and_its_mode_through_the_variables() {
        let mut field = Data::source();
        let core = crate::core::Data::source();
        let opcode = |name: &str| field.handlers.iter().position(|h| h.strip_prefix("ScrCmd_") == Some(name)).unwrap_or_else(|| panic!("no {name}")) as u8;
        let (cry, end) = (opcode("playmoncry"), opcode("end"));
        let at = field.bytes.len() as u32;
        // playmoncry VAR_0x8005, VAR_0x8004; playmoncry SPECIES 25 (a plain number), 1; end
        field.bytes.extend([cry, 0x05, 0x80, 0x04, 0x80, cry, 25, 0, 1, 0, end]);
        field.labels.insert("TestPlayCry".into(), at);
        let mut state = State::new(&core, 42, 1234);
        state.events.var_set(0x8005, 7).unwrap();
        state.events.var_set(0x8004, 2).unwrap();
        let mut vm = Vm::start(&field, "TestPlayCry").unwrap();
        let mut seen = Vec::new();
        for _ in 0..8 {
            match vm.run(&field, &core, &mut state, 64).unwrap() {
                Step::End => break,
                Step::Host(h) => seen.push(h),
                Step::Budget => {}
            }
        }
        assert_eq!(seen, [Host::PlayCry { species: 7, mode: 2 }, Host::PlayCry { species: 25, mode: 1 }]);
    }

    /// S-2: the commands the runner lacked, each reached in a FireRed script of the first part (with its arguments
    /// read as FireRed reads them, so the script goes on): the money box, the shop, setmetatile, the grid choice, the
    /// sign frame and the cry.
    #[test]
    fn the_link_room_message_runs_and_setwarp_sets_the_way_back() {
        let field = Data::source();
        let core = crate::core::Data::source();
        let mut state = State::new(&core, 42, 1234);
        // The wireless room's line comes up as a message, with the script's own text address.
        let mut vm = Vm::start(&field, "CableClub_EventScript_EnterWirelessLinkRoom").unwrap();
        let first = match vm.run(&field, &core, &mut state, 64).unwrap() {
            Step::Host(Host::Message(a)) => a,
            other => panic!("{other:?}"),
        };
        assert_eq!(field.label("CableClub_Text_DirectYouToYourRoom").unwrap(), first);
        // The Safari Zone's out-of-balls script sets the way back to the gate (4, 1) and ends; the warp itself comes after it.
        let mut vm = Vm::start(&field, "SafariZone_EventScript_OutOfBallsMidBattle").unwrap();
        for _ in 0..50 {
            if matches!(vm.run(&field, &core, &mut state, 64).unwrap(), Step::End) {
                break;
            }
        }
        assert!(vm.set_warp.is_some_and(|(_, x, y)| (x, y) == (4, 1)), "{:?}", vm.set_warp);
    }

    #[test]
    fn the_first_part_s_missing_commands_run() {
        let field = Data::source();
        let core = crate::core::Data::source();
        let reach = |label: &str, want: &dyn Fn(&Host) -> bool| {
            let mut state = State::new(&core, 42, 1234);
            state.add_money(3000);
            let mut vm = Vm::start(&field, label).unwrap();
            let mut seen = false;
            for _ in 0..200 {
                match vm.run(&field, &core, &mut state, 64).unwrap_or_else(|e| panic!("{label}: {e}")) {
                    Step::End => break,
                    Step::Host(h) => seen |= want(&h),
                    Step::Budget => {}
                }
                if seen {
                    break;
                }
            }
            seen
        };
        assert!(reach("PewterCity_Museum_1F_EventScript_EntranceTrigger", &|h| matches!(h, Host::MoneyBox(true))));
        assert!(reach("ViridianCity_Mart_EventScript_HideQuestionnaire", &|h| matches!(h, Host::SetMetatile { x: 1, y: 3, impassable: true, .. })));
        assert!(reach("ViridianCity_School_EventScript_ChooseBlackboardTopic", &|h| matches!(h, Host::Choice(Request::Grid { left: 7, top: 1, columns: 3, flag: 0, .. }))));
        // A sign's frame and a cry: no request, the script runs on to its end.
        assert!(!reach("PalletTown_EventScript_SignLadyShowSign", &|_| false));
        assert!(!reach("ViridianCity_House_EventScript_Speary", &|_| false));
    }

    /// BUG-5e1a7b9f: BILL's tag over "{PLAYER} accepted the METEORITE from BILL.", CELIO's over "Obtained the TRI-PASS!". Every text of
    /// every file is walked, not a list of names.
    #[test]
    fn a_line_that_tells_what_the_player_did_or_got_is_no_one_s() {
        let field = Data::source();
        let telling: Vec<u32> = field.texts.iter().filter(|(_, t)| ["{PLAYER} ", "{PLAYER}'s ", "Obtained ", "Received "].iter().any(|s| t.starts_with(s))).map(|(at, _)| *at).collect();
        assert!(telling.len() > 80, "{}", telling.len());
        for label in ["OneIsland_PokemonCenter_1F_Text_AcceptedMeteoriteFromBill", "OneIsland_PokemonCenter_1F_Text_ObtainedTriPass"] {
            assert!(telling.contains(&field.labels[label]), "{label}");
        }
        let tagged: Vec<&str> = telling.iter().filter(|at| !field.is_system_text(**at)).filter_map(|at| field.texts.get(at).map(String::as_str)).collect();
        assert!(tagged.is_empty(), "{tagged:?}");
        assert!(!tells_of_the_player("{PLAYER}, this is for you.") && !tells_of_the_player("{PLAYER}! Wait!"), "spoken to him");
    }

    /// The owner's 0.17.0 photo: "It was placed in BOX ..." carried the shop man's name tag. A system text (FireRed's pc_transfer.inc,
    /// obtain_item.inc, ...) is the game's, so no name tag is its; a person's own line, said just before it, keeps the tag.
    #[test]
    fn a_system_text_carries_no_speakers_name() {
        let field = Data::source();
        for label in ["Text_MonSentToBoxInSomeonesPC", "Text_MonSentToBoxInBillsPC", "Text_ObtainedTheX", "Text_FoundOneItem", "Text_BagIsFull", "Text_NoMoreRoomForPokemon"] {
            assert!(field.is_system_text(field.labels[label]), "{label}");
        }
        for label in ["Route15_WestEntrance_2F_Text_ExplainExpShare", "Route11_EastEntrance_2F_Text_ExplainItemfinder"] {
            assert!(!field.is_system_text(field.labels[label]), "{label} is a person's line");
        }
        // A line that names its speaker is that person's, in whatever file it stands (BUG-5e1a7b9f: MOM's, in white_out.inc, showed
        // her tag on the first page only).
        let named: Vec<&str> = SYSTEM_TEXTS.iter().copied().filter(|l| {
            let text = field.labels.get(*l).and_then(|at| field.text(*at).ok()).unwrap_or("");
            text.split_once(": ").is_some_and(|(who, _)| !who.is_empty() && who.len() <= 12 && who.chars().all(|c| c.is_uppercase() || " .".contains(c)))
        }).collect();
        assert_eq!(named, Vec::<&str>::new(), "named lines listed as the game's own");
    }

    /// OW-4: every label of the own-words table is a text of FireRed's, and the field shows the table's line for it: the bedroom's
    /// sign and console, each read through its real script, and the {BUTTON:} mark is filled with the device's name.
    #[test]
    fn the_games_own_lines_replace_firereds_for_their_labels() {
        let (field, core) = (Data::source(), crate::core::Data::source());
        let rows = crate::own_words::table();
        for row in &rows {
            let at = field.label(&row.label).unwrap();
            assert!(field.text(at).is_ok(), "{} is a text of FireRed's", row.label);
            assert_eq!(field.own_line(at), Some(row.line.as_str()));
        }
        let shown = |script: &str| {
            let mut state = State::new(&core, 1, 2);
            let mut vm = Vm::start(&field, script).unwrap();
            for _ in 0..16 {
                if let Step::Host(Host::Message(a)) = vm.run(&field, &core, &mut state, 64).unwrap() {
                    return field.own_line(a).map(str::to_string);
                }
            }
            None
        };
        assert_eq!(shown("PalletTown_PlayersHouse_2F_EventScript_Sign").as_deref(), Some("Welcome to FireRed Reforged 3D!\\nEnjoy your adventure!"));
        assert!(shown("PalletTown_PlayersHouse_2F_EventScript_NES").unwrap().starts_with("{PLAYER} played with the\\nNintendo Switch."));
        let name = |n: &str| (n == "MENU").then(|| "Enter".to_string());
        assert_eq!(crate::own_words::fill("Press {BUTTON:MENU} to open the MENU!", &name).unwrap(), "Press Enter to open the MENU!");
        assert!(crate::own_words::fill("Press {BUTTON:Z}!", &name).is_err());
        // Every mark a row uses is one the prompt bar names, and a filled line has no brace left.
        for row in &rows {
            let filled = crate::own_words::fill(&row.line, &|_| Some("X".to_string())).unwrap();
            assert!(!filled.contains("{BUTTON"), "{}", row.label);
        }
    }

    /// The MACH BIKE and the ACRO BIKE do not exist in FireRed's play: no script of the game gives either one (an `additem` or a
    /// `giveitem`'s item variable set to it), so a player can never hold them.
    #[test]
    fn nobody_gives_the_mach_bike_or_the_acro_bike() {
        let (field, core) = (Data::source(), crate::core::Data::source());
        for bike in ["ITEM_MACH_BIKE", "ITEM_ACRO_BIKE"] {
            let id = core.ids[bike].to_le_bytes();
            let additem = field.bytes.windows(3).any(|w| w[0] == 0x44 && w[1..] == id);
            let giveitem = field.bytes.windows(5).any(|w| w[0] == 0x16 && w[1] == 0x00 && w[2] == 0x80 && w[3..] == id);
            assert!(!additem && !giveitem, "{bike} is given by a script");
        }
    }

    /// BL-3199: FireRed wipes the temporary flags and variables at every map load (ClearTempFieldEventData), so the sign lady's
    /// FLAG_TEMP_2 does not reach OAK in the lab. With the flag left alive OAK thanks the player for a complete POKeDEX; after the
    /// map load he starts the parcel scene. A save that holds the stale flag, loaded, behaves the same.
    #[test]
    fn a_map_load_clears_the_temporary_flags_so_oak_gives_the_pokedex() {
        let (field, core) = (Data::source(), crate::core::Data::source());
        let first_text = |state: &mut State, label: &str| {
            let mut vm = Vm::start(&field, label).unwrap();
            for _ in 0..64 {
                match vm.run(&field, &core, state, 64).unwrap() {
                    Step::Host(Host::Message(a)) => return Some(a),
                    Step::End => return None,
                    _ => {}
                }
            }
            None
        };
        let mut state = State::new(&core, 1, 2);
        // The story at the lab door with the parcel: Oak's lab scene 5, the Mart's 1 (the parcel received).
        state.events.var_set(0x4055, 5).unwrap();
        state.events.var_set(0x4057, 1).unwrap();
        // Talking to the sign lady (her script sets FLAG_TEMP_2) ...
        let mut vm = Vm::start(&field, "PalletTown_EventScript_SignLady").unwrap();
        for _ in 0..64 {
            if let Step::End = vm.run(&field, &core, &mut state, 64).unwrap() {
                break;
            }
        }
        assert!(state.events.flag_get(2), "the sign lady sets FLAG_TEMP_2");
        let thanks = field.label("PokedexRating_Text_ThankYouMadeDreamReality").unwrap();
        let scene = field.label("PalletTown_ProfessorOaksLab_Text_OakHaveSomethingForMe").unwrap();
        let stale = state.clone();
        assert_eq!(first_text(&mut state.clone(), "PalletTown_ProfessorOaksLab_EventScript_ProfOak"), Some(thanks), "the fault: the flag lives on");
        // ... and the map load into the lab: OAK starts the POKeDEX scene.
        state.map_loaded();
        assert!(!state.events.flag_get(2) && state.events.var_get(0x4055).unwrap() == 5, "only the temporary values go");
        assert_eq!(first_text(&mut state, "PalletTown_ProfessorOaksLab_EventScript_ProfOak"), Some(scene));
        // A save written with the stale flag, loaded (written, read, then the load's map_loaded), behaves the same.
        let mut loaded: State = serde_json::from_str(&serde_json::to_string(&stale).unwrap()).unwrap();
        assert!(loaded.events.flag_get(2));
        loaded.map_loaded();
        assert_eq!(first_text(&mut loaded, "PalletTown_ProfessorOaksLab_EventScript_ProfOak"), Some(scene));
        // Exactly what ClearTempFieldEventData clears and no more: a flag and a variable just outside its ranges stay.
        let mut s = State::new(&core, 1, 2);
        for f in [0x1F, 0x20, 0x803, 0x804, 0x805, 0x806, 0x807, 0x842, 0x843] {
            s.events.flag_set(f);
        }
        for v in [0x400F, 0x4010] {
            s.events.var_set(v, 9).unwrap();
        }
        s.map_loaded();
        let kept: Vec<u16> = [0x1F, 0x20, 0x803, 0x804, 0x805, 0x806, 0x807, 0x842, 0x843].into_iter().filter(|f| s.events.flag_get(*f)).collect();
        assert_eq!(kept, [0x20, 0x806, 0x843]);
        assert_eq!((s.events.var_get(0x400F).unwrap(), s.events.var_get(0x4010).unwrap()), (0, 9));
    }

    /// BL-3227: a trainer already fought is not fought again when talked to. Through YOUNGSTER BEN's own script on
    /// Route 3 (a single battle) and BROCK's (a battle that goes on into a script): not fought, the script reaches
    /// the battle; fought, it never does, the trainer turns to the player, and BEN's line for after the battle is the
    /// one shown.
    #[test]
    fn a_trainer_already_fought_is_not_fought_again_when_talked_to() {
        let field = Data::source();
        let core = crate::core::Data::source();
        for (script, trainer) in [("Route3_EventScript_Ben", 89u16), ("PewterCity_Gym_EventScript_Brock", 414)] {
            for fought in [false, true] {
                let mut state = State::new(&core, 42, 1234);
                if fought {
                    state.events.flag_set(0x500 + trainer);
                    // BROCK's script after the command gives TM39 once: taken already, so his own line follows.
                    state.events.flag_set(0x254); // FLAG_GOT_TM39_FROM_BROCK
                }
                let mut vm = Vm::start(&field, script).unwrap();
                let (mut battle, mut faced, mut shown) = (None, false, vec![]);
                for _ in 0..96 {
                    match vm.run(&field, &core, &mut state, 32).unwrap() {
                        Step::Host(Host::TrainerBattle { trainer, .. }) => {
                            battle = Some(trainer);
                            break;
                        }
                        Step::Host(Host::FacePlayer) => faced = true,
                        Step::Host(Host::Message(a)) => shown.push(a),
                        Step::End => break,
                        _ => {}
                    }
                }
                assert_eq!(battle, (!fought).then_some(trainer), "{script}, fought {fought}");
                if fought {
                    assert!(faced, "{script}: the trainer turns to the player");
                    if script == "Route3_EventScript_Ben" {
                        assert_eq!(shown, [field.label("Route3_Text_BenPostBattle").unwrap()], "his line for after the battle, and no other");
                    } else {
                        assert!(!shown.is_empty(), "{script}: a line of his own is shown");
                    }
                }
            }
        }
    }

    /// BL-3274: FireRed's trainer says his intro before the battle (EventScript_DoTrainerBattle: ShowTrainerIntroSpeech, the
    /// wait, a button, then dotrainerbattle): BROCK's script shows BrockIntro, waits for it, and only then reaches the
    /// battle; a trainer already fought says no intro.
    #[test]
    fn a_trainer_says_his_intro_before_the_battle() {
        let field = Data::source();
        let core = crate::core::Data::source();
        let intro = field.label("PewterCity_Gym_Text_BrockIntro").unwrap();
        for fought in [false, true] {
            let mut state = State::new(&core, 42, 1234);
            if fought {
                state.events.flag_set(0x500 + 414);
                state.events.flag_set(0x254);
            }
            let mut vm = Vm::start(&field, "PewterCity_Gym_EventScript_Brock").unwrap();
            let mut order = vec![];
            for _ in 0..96 {
                match vm.run(&field, &core, &mut state, 32).unwrap() {
                    Step::Host(Host::Message(a)) => order.push(format!("message {}", if a == intro { "intro" } else { "other" })),
                    Step::Host(Host::WaitMessage) => order.push("waitmessage".into()),
                    Step::Host(Host::WaitButton) => order.push("waitbutton".into()),
                    Step::Host(Host::TrainerBattle { .. }) => {
                        order.push("battle".into());
                        break;
                    }
                    Step::End => break,
                    _ => {}
                }
            }
            if fought {
                assert!(!order.contains(&"message intro".to_string()), "{order:?}");
            } else {
                let at = order.iter().position(|s| s == "message intro").expect("the intro is shown");
                assert_eq!(&order[at..], ["message intro", "waitmessage", "waitbutton", "battle"], "{order:?}");
            }
        }
    }

    /// S-2: trainerbattle_no_intro (mode 3, TRAINER_BATTLE_SINGLE_NO_INTRO_TEXT): MIGUEL's battle in Mt. Moon starts
    /// with his loss text kept, and the script goes on after it.
    #[test]
    fn a_no_intro_trainer_battle_is_mode_3() {
        let field = Data::source();
        let core = crate::core::Data::source();
        let mut state = State::new(&core, 42, 1234);
        let mut vm = Vm::start(&field, "MtMoon_B2F_EventScript_BattleMiguel").unwrap();
        for _ in 0..64 {
            if let Step::Host(Host::TrainerBattle { mode, trainer, .. }) = vm.run(&field, &core, &mut state, 32).unwrap() {
                assert_eq!((mode, trainer), (3, 170)); // TRAINER_SUPER_NERD_MIGUEL
                assert_eq!(vm.battle_defeat_text, field.label("MtMoon_B2F_Text_MiguelDefeat").unwrap());
                assert!(vm.post_battle_pc.is_some());
                return;
            }
        }
        panic!("MIGUEL's script did not reach dotrainerbattle");
    }

    #[test]
    fn viridian_mart_parcel_scene_gives_oaks_parcel_and_sets_vars() {
        let field = Data::source();
        let core = crate::core::Data::source();
        let mut state = State::new(&core, 42, 1234);
        let mut vm = Vm::start(&field, "ViridianCity_Mart_EventScript_ParcelScene").unwrap();
        let mut steps = 0;
        loop {
            match vm.run(&field, &core, &mut state, 32).unwrap() {
                Step::End => break,
                Step::Budget => {}
                Step::Host(_host) => {}
            }
            steps += 1;
            assert!(steps < 200, "Script took too many steps");
        }
        let oaks_parcel = core.ids["ITEM_OAKS_PARCEL"];
        assert!(state.bag.has(&core, oaks_parcel, 1));
        assert_eq!(state.events.var_get(0x4057).unwrap(), 1); // VAR_MAP_SCENE_VIRIDIAN_CITY_MART
        assert_eq!(state.events.var_get(0x4055).unwrap(), 5); // VAR_MAP_SCENE_PALLET_TOWN_PROFESSOR_OAKS_LAB

        // Owner D-1056: Daisy's gift is owed (Modern) only once the parcel is delivered and while the map is not held; her own script
        // (what leaving Route 1 runs) gives it once, and then nothing is owed.
        assert!(!state.daisy_gift_due(&core), "the parcel is not delivered yet");
        // Now run Oak's lab dex scene with the parcel delivered
        state.events.var_set(0x800c, 2).unwrap(); // VAR_FACING = DIR_NORTH
        let mut vm_oak =
            Vm::start(&field, "PalletTown_ProfessorOaksLab_EventScript_ProfOak").unwrap();
        let mut steps = 0;
        loop {
            match vm_oak.run(&field, &core, &mut state, 32).unwrap() {
                Step::End => break,
                Step::Budget => {}
                Step::Host(_host) => {}
            }
            steps += 1;
            assert!(steps < 500, "Oak script took too many steps");
        }
        assert!(!state.bag.has(&core, oaks_parcel, 1));
        assert!(state.events.flag_get(0x829)); // FLAG_SYS_POKEDEX_GET
        let poke_ball = core.ids["ITEM_POKE_BALL"];
        assert!(state.bag.has(&core, poke_ball, 5));
        assert_eq!(state.events.var_get(0x4055).unwrap(), 6); // VAR_MAP_SCENE_PALLET_TOWN_PROFESSOR_OAKS_LAB
        assert_eq!(state.events.var_get(0x4057).unwrap(), 2); // VAR_MAP_SCENE_VIRIDIAN_CITY_MART
        assert_eq!(state.events.var_get(0x4051).unwrap(), 1); // VAR_MAP_SCENE_VIRIDIAN_CITY_OLD_MAN
        assert_eq!(state.events.var_get(0x4058).unwrap(), 1); // VAR_MAP_SCENE_PALLET_TOWN_RIVALS_HOUSE
        assert_eq!(state.events.var_get(0x4054).unwrap(), 1); // VAR_MAP_SCENE_ROUTE22
        // Parcel delivered, no Town Map: Daisy's gift is owed; her own GiveTownMap script (the one leaving Route 1 runs) gives the map, once.
        assert!(!state.has_town_map(&core) && state.daisy_gift_due(&core));
        let mut vm = Vm::start(&field, crate::core::DAISY_GIFT_SCRIPT).unwrap();
        let mut steps = 0;
        loop {
            match vm.run(&field, &core, &mut state, 32).unwrap() {
                Step::End => break,
                Step::Budget => {}
                Step::Host(_host) => {}
            }
            steps += 1;
            assert!(steps < 200, "Daisy's gift took too many steps");
        }
        assert!(state.has_town_map(&core), "the Town Map is in the bag");
        assert!(!state.daisy_gift_due(&core), "nothing is owed once the map is held");
        // Only the step that leaves Route 1 runs it (owed again would be true here: so the map was taken out for the check).
        let mut owed = state.clone();
        owed.bag = crate::core::State::new(&core, 42, 1234).bag;
        assert!(owed.daisy_gift_on_leaving(&core, crate::core::ROUTE_1, "pallet") && owed.daisy_gift_on_leaving(&core, crate::core::ROUTE_1, "viridian"));
        assert!(!owed.daisy_gift_on_leaving(&core, crate::core::ROUTE_1, crate::core::ROUTE_1), "still on Route 1");
        assert!(!owed.daisy_gift_on_leaving(&core, "pallet", "viridian"), "not leaving Route 1");
        assert!(!state.daisy_gift_on_leaving(&core, crate::core::ROUTE_1, "pallet"), "the map is held: once");
        let mut original = state.clone();
        original.rules = Some(crate::core::Rules::firered());
        original.bag = crate::core::State::new(&core, 42, 1234).bag;
        assert!(!original.has_town_map(&core) && !original.daisy_gift_due(&core), "FireRed original owes no gift");
    }

    /// BL-2861 T6 (D-41): Mom's "rest a while" branch runs to its end through the engine and heals.
    /// With the story scripts off it is started directly: her script's story gate (the rival battle in
    /// Oak's lab) is part of the story the player turned off.
    #[test]
    fn mom_heal_branch_heals_party() {
        let field = Data::source();
        let core = crate::core::Data::source();
        let mut state = State::new(&core, 42, 1234);
        let squirtle = core.ids["SPECIES_SQUIRTLE"];
        let mut mon = crate::core::Pokemon::create(&core, &mut state.rng, squirtle, 5, 32, None, crate::core::OtId::Player, state.trainer_id).unwrap();
        let max_hp = mon.hp;
        mon.hp = 1;
        state.add_party(mon).unwrap();
        let mut vm = Vm::start(&field, "PalletTown_PlayersHouse_1F_EventScript_MomHeal").unwrap();
        let mut hosts = Vec::new();
        for _ in 0..200 {
            match vm.run(&field, &core, &mut state, 32) {
                Ok(Step::End) => break,
                Ok(Step::Budget) => {}
                Ok(Step::Host(host)) => {
                    if let Host::Special { name, .. } = &host {
                        if name == "HealPlayerParty" {
                            state.heal_party(&core).unwrap();
                        }
                    }
                    hosts.push(format!("{host:?}"));
                }
                Err(e) => panic!("Mom's heal stopped: {e}; hosts so far {hosts:?}"),
            }
        }
        eprintln!("mom heal hosts: {hosts:?}");
        assert_eq!(state.party[0].hp, max_hp);
    }

    #[test]
    fn viridian_pokemon_center_nurse_heals_party() {
        let field = Data::source();
        let core = crate::core::Data::source();
        let mut state = State::new(&core, 42, 1234);
        let charmander = core.ids["SPECIES_CHARMANDER"];
        let mut mon = crate::core::Pokemon::create(
            &core,
            &mut state.rng,
            charmander,
            5,
            32,
            None,
            crate::core::OtId::Player,
            state.trainer_id,
        )
        .unwrap();
        let max_hp = mon.hp;
        mon.hp = 1; // Injured
        mon.pp[0] = 0; // Depleted move PP
        state.add_party(mon).unwrap();

        let mut vm = Vm::start(&field, "ViridianCity_PokemonCenter_1F_EventScript_Nurse").unwrap();
        let mut steps = 0;
        loop {
            match vm.run(&field, &core, &mut state, 32).unwrap() {
                Step::End => break,
                Step::Budget => {}
                Step::Host(host) => {
                    match host {
                        Host::Choice(Request::Multichoice { .. }) => {
                            // Player selects "Yes" (choice index 0)
                            state.events.var_set(0x800d, 0).unwrap();
                        }
                        Host::Special { name, destination } => {
                            if name == "HealPlayerParty" {
                                state.heal_party(&core).unwrap();
                            } else if name == "IsPlayerNotInTrainerTowerLobby" {
                                let dest = destination.unwrap_or(0x800d);
                                state.events.var_set(dest, 1).unwrap();
                            } else if name == "BufferUnionRoomPlayerName" {
                                let dest = destination.unwrap_or(0x800d);
                                state.events.var_set(dest, 0).unwrap();
                            }
                        }
                        _ => {}
                    }
                }
            }
            steps += 1;
            assert!(steps < 200, "Nurse script took too many steps");
        }
        assert_eq!(state.party[0].hp, max_hp);
        assert!(state.party[0].pp[0] > 0);
    }

    /// No text box is drawn while the Center's machine is watched (main.rs hud), so the nurse's words must lie outside the effect:
    /// each of her four lines is said once, the one ahead of the effect waited for, none from the effect's start to its end.
    #[test]
    fn every_line_of_the_nurses_heal_is_said_once_and_none_while_the_machine_works() {
        let field = Data::source();
        let core = crate::core::Data::source();
        let mut state = State::new(&core, 42, 1234);
        let mon = crate::core::Pokemon::create(&core, &mut state.rng, core.ids["SPECIES_CHARMANDER"], 5, 32, None, crate::core::OtId::Player, state.trainer_id).unwrap();
        state.add_party(mon).unwrap();
        let mut vm = Vm::start(&field, "ViridianCity_PokemonCenter_1F_EventScript_Nurse").unwrap();
        let (mut said, mut marks) = (Vec::new(), Vec::new());
        for steps in 0.. {
            assert!(steps < 200, "the nurse's script did not end");
            match vm.run(&field, &core, &mut state, 32).unwrap() {
                Step::End => break,
                Step::Budget => {}
                Step::Host(Host::Message(address)) => {
                    said.push(address);
                    marks.push("line");
                }
                Step::Host(Host::WaitMessage) => marks.push("waited"),
                Step::Host(Host::DoFieldEffect(_)) => marks.push("machine"),
                Step::Host(Host::WaitFieldEffect(_)) => marks.push("done"),
                Step::Host(Host::Choice(Request::Multichoice { .. })) => { state.events.var_set(0x800d, 0).unwrap(); }
                Step::Host(Host::Special { name, destination }) if name == "IsPlayerNotInTrainerTowerLobby" => { state.events.var_set(destination.unwrap_or(0x800d), 1).unwrap(); }
                Step::Host(Host::Special { name, destination }) if name == "BufferUnionRoomPlayerName" => { state.events.var_set(destination.unwrap_or(0x800d), 0).unwrap(); }
                Step::Host(_) => {}
            }
        }
        let mut each = said.clone();
        each.sort_unstable();
        each.dedup();
        assert_eq!((said.len(), each.len()), (4, 4), "welcome, I'll take them, restored, come again: {said:?}");
        let machine = marks.iter().position(|m| *m == "machine").expect("the machine works");
        assert_eq!(&marks[machine - 2..machine + 2], ["line", "waited", "machine", "done"], "{marks:?}");
    }


    /// S-7 pick-ups: one pick-up script run to its end as the field runs it: the item specials by `item_special`,
    /// removeobject by `Actors::remove` (its flag set), no question asked. The texts shown (by address) and the strings.
    fn pick_up(field: &Data, core: &CoreData, state: &mut State, actors: &mut crate::actors::Actors, label: &str) -> Result<(Vec<u32>, [String; 3]), String> {
        let mut vm = Vm::start(field, label)?;
        let mut shown = Vec::new();
        for _ in 0..256 {
            match vm.run(field, core, state, 64)? {
                Step::End => return Ok((shown, vm.strings.clone())),
                Step::Host(Host::Message(a)) => shown.push(a),
                Step::Host(Host::Special { name, destination }) => {
                    let mut strings = vm.strings.clone();
                    item_special(&name, destination, &mut strings, core, state).ok_or(format!("special {name}"))??;
                    vm.strings = strings;
                }
                Step::Host(Host::Object { command, id, .. }) if command == "removeobject" => actors.remove(id, state),
                _ => {}
            }
        }
        Err(format!("{label} did not end"))
    }
    /// Every item in the BAG, counted (any pocket).
    fn items_held(state: &State) -> u32 {
        state.bag.pockets.iter().flatten().filter(|s| s.item != 0).map(|s| u32::from(s.quantity)).sum()
    }
    /// One item's count in the BAG.
    fn held(core: &CoreData, state: &State, item: &str) -> u16 {
        let id = core.ids[item];
        core.pocket(id).map_or(0, |p| state.bag.pockets[p].iter().filter(|s| s.item == id).map(|s| s.quantity).sum())
    }
    /// Takes one item ball of `map` (its object) in `state` as the field does: VAR_LAST_TALKED is its local id.
    fn take_ball(field: &Data, core: &CoreData, actor_data: &crate::actors::Data, state: &mut State, map: &str, o: &crate::actors::Object) -> Result<(Vec<u32>, [String; 3], crate::actors::Actors), String> {
        let mut actors = crate::actors::Actors::default();
        actors.load(actor_data, map, state, &[])?;
        state.events.var_set(0x800f, o.local_id)?;
        let (shown, strings) = pick_up(field, core, state, &mut actors, &o.script)?;
        Ok((shown, strings, actors))
    }
    /// Finds one hidden item in `state` as the field does (field::hidden_item_vars, then FireRed's script).
    fn find_hidden(field: &Data, core: &CoreData, state: &mut State, h: &crate::HiddenItem) -> Result<(Vec<u32>, [String; 3]), String> {
        hidden_item_vars(h, core, state)?;
        pick_up(field, core, state, &mut crate::actors::Actors::default(), "EventScript_HiddenItemScript")
    }

    /// S-7 (E6, SO-8): every item ball and every hidden item of every imported map is picked up by FireRed's own script:
    /// the item is in the BAG, its flag is set, FireRed's lines are said ("found one", or the TM's with its move, then
    /// "put ... in the ... POCKET") and a ball is gone. Zero that cannot. Apart, counted: the story's own balls (a
    /// starter, an ELECTRODE, the SILPH SCOPE: their scenes' scripts), the hidden items underfoot (the ITEMFINDER's) and
    /// the GAME CORNER's coins (the COIN CASE's). Every ball and hidden item of the maps is one of these.
    #[test]
    fn every_item_ball_and_hidden_item_can_be_picked_up() {
        let (field, core, actor_data) = (Data::source(), CoreData::source(), crate::actors::Data::source());
        let (found, found_n, tm, put) = (
            field.labels["Text_FoundOneItem"],
            field.labels["Text_FoundXItems"],
            field.labels["Text_FoundTMHMContainsMove"],
            field.labels["Text_PutItemAway"],
        );
        let (mut balls, mut story_balls, mut tms, mut hidden, mut underfoot, mut coins) = (0, 0, 0, 0, 0, 0);
        let mut cannot = Vec::new();
        let mut maps: Vec<_> = actor_data.maps.keys().cloned().collect();
        maps.sort();
        for map in &maps {
            let m = &actor_data.maps[map];
            for o in m.objects.iter().filter(|o| o.graphics == "OBJ_EVENT_GFX_ITEM_BALL") {
                if !o.script.contains("_EventScript_Item") {
                    story_balls += 1;
                    continue;
                }
                balls += 1;
                let mut state = State::new(&core, 42, 1234);
                let before = items_held(&state);
                match take_ball(&field, &core, &actor_data, &mut state, map, o) {
                    Ok((shown, strings, actors)) => {
                        let gone = !actors.actors.iter().any(|a| a.object.local_id == o.local_id && a.present);
                        let said = shown.last() == Some(&put) && (shown.contains(&found) || shown.contains(&tm));
                        if shown.contains(&tm) {
                            tms += 1;
                            if strings[0].is_empty() {
                                cannot.push(format!("{map} {}: no move named", o.script));
                            }
                        }
                        if !(gone && said && o.flag != 0 && state.events.flag_get(o.flag) && items_held(&state) > before) {
                            cannot.push(format!("{map} {}: gone {gone} said {said} shown {shown:?}", o.script));
                        }
                    }
                    Err(e) => cannot.push(format!("{map} {}: {e}", o.script)),
                }
            }
            for h in &m.hidden {
                if h.underfoot {
                    underfoot += 1;
                    continue;
                }
                if h.item == "ITEM_NONE" {
                    coins += 1;
                    continue;
                }
                hidden += 1;
                let mut state = State::new(&core, 42, 1234);
                let before = held(&core, &state, &h.item);
                match find_hidden(&field, &core, &mut state, h) {
                    Ok((shown, _)) => {
                        let line = if h.quantity == 1 { found } else { found_n };
                        let ok = shown == [line, put] && state.events.flag_get(h.flag) && held(&core, &state, &h.item) == before + h.quantity;
                        if !ok {
                            cannot.push(format!("{map} {} at {:?}: shown {shown:?}", h.item, h.at));
                        }
                    }
                    Err(e) => cannot.push(format!("{map} {} at {:?}: {e}", h.item, h.at)),
                }
            }
        }
        assert_eq!(cannot, Vec::<String>::new(), "every one can be picked up");
        assert!(tms > 0, "a TM ball says its move");
        // The counts of the maps the game has: FireRed's map.json files hold 178 balls (168 with an `_EventScript_Item` script, 10 of the story),
        // all of them here; the three more story balls (two, and MELTAN's in the Power Plant) are the game's own scenes' (own-scenes.json). Hidden: 165 to find (one in the Dunsparce Tunnel or a Center's upper floor, maps batch 3), 6 underfoot, 12 coin spots.
        assert_eq!((balls, story_balls), (168, 13), "the 181 balls");
        assert_eq!((hidden, underfoot, coins), (165, 6, 12), "the 183 hidden items");
    }

    /// The Game Corner's coin spots (the 12 hidden items whose item is ITEM_NONE), each through FireRed's own script
    /// (EventScript_HiddenItemScript's coin branch): with the COIN CASE the coins are added, the spot's flag is set and the two
    /// lines are said; without it the coins are found and left ("nothing to put them in"), flag clear; with a case that has no room
    /// for them the coins stay where they were and the case is full.
    #[test]
    fn every_coin_spot_gives_its_coins_to_the_coin_case_and_only_to_it() {
        let (field, core, actor_data) = (Data::source(), CoreData::source(), crate::actors::Data::source());
        let label = |n: &str| field.labels[n];
        let (found, put, nothing, full) = (label("Text_FoundXCoins"), label("Text_PutCoinsAwayInCoinCase"), label("Text_NothingToPutThemIn"), label("Text_CoinCaseIsFull"));
        const FLAG_GOT_COIN_CASE: u16 = 0x243;
        let mut spots = 0;
        let mut cannot = Vec::new();
        for (map, m) in &actor_data.maps {
            for h in m.hidden.iter().filter(|h| h.item == "ITEM_NONE" && !h.underfoot) {
                spots += 1;
                // With the case.
                let mut state = State::new(&core, 42, 1234);
                state.events.flag_set(FLAG_GOT_COIN_CASE);
                state.coins = 5;
                match find_hidden(&field, &core, &mut state, h) {
                    Ok((shown, strings)) => {
                        let ok = shown == [found, put] && state.coins == 5 + h.quantity && state.events.flag_get(h.flag) && strings[1] == "COINS" && strings[0] == h.quantity.to_string();
                        if !ok {
                            cannot.push(format!("{map} with the case at {:?}: shown {shown:?} coins {}", h.at, state.coins));
                        }
                    }
                    Err(e) => cannot.push(format!("{map} {:?}: {e}", h.at)),
                }
                // Without it.
                let mut state = State::new(&core, 42, 1234);
                match find_hidden(&field, &core, &mut state, h) {
                    Ok((shown, _)) if shown == [found, nothing] && state.coins == 0 && !state.events.flag_get(h.flag) => {}
                    other => cannot.push(format!("{map} without the case at {:?}: {other:?}", h.at)),
                }
                // A case with no room for them.
                let mut state = State::new(&core, 42, 1234);
                state.events.flag_set(FLAG_GOT_COIN_CASE);
                state.coins = 9999;
                match find_hidden(&field, &core, &mut state, h) {
                    Ok((shown, _)) if shown == [found, full] && state.coins == 9999 && !state.events.flag_get(h.flag) => {}
                    other => cannot.push(format!("{map} with a full case at {:?}: {other:?}", h.at)),
                }
            }
        }
        assert_eq!(cannot, Vec::<String>::new());
        assert_eq!(spots, 12, "the Game Corner's twelve");
    }

    /// The counter and the prize clerks through FireRed's own scripts: 50 COINS cost 1000 and are refused for a case too full or a
    /// purse too light; a TM prize takes its coins and gives the TM, and is refused for too few; a Pokemon prize (ABRA, 180) is
    /// given at level 9 and takes its coins.
    #[test]
    fn the_counter_and_the_prize_clerks_trade_coins_as_firered_does() {
        let (field, core) = (Data::source(), CoreData::source());
        let run = |state: &mut State, label: &str| {
            let mut vm = Vm::start(&field, label).unwrap();
            let mut shown = Vec::new();
            for _ in 0..256 {
                match vm.run(&field, &core, state, 64).unwrap() {
                    Step::End => return shown,
                    Step::Host(Host::Message(a)) => shown.push(a),
                    _ => {}
                }
            }
            panic!("{label} did not end");
        };
        let label = |n: &str| field.labels[n];
        let mut state = State::new(&core, 42, 1234);
        state.money = 3000;
        let shown = run(&mut state, "CeladonCity_GameCorner_EventScript_Buy50Coins");
        assert_eq!((state.coins, state.money), (50, 2000));
        assert!(shown.contains(&label("CeladonCity_GameCorner_Text_HereAreYourCoins")));
        // Too little money: nothing changes. A case with no room for 50: nothing changes.
        state.money = 500;
        run(&mut state, "CeladonCity_GameCorner_EventScript_Buy50Coins");
        assert_eq!((state.coins, state.money), (50, 500));
        state.money = 5000;
        state.coins = 9960;
        run(&mut state, "CeladonCity_GameCorner_EventScript_Buy50Coins");
        assert_eq!((state.coins, state.money), (9960, 5000));
        // A TM prize: TM24 for 4000.
        let tm24 = core.ids["ITEM_TM24"];
        state.coins = 5000;
        state.events.var_set(0x4001, tm24).unwrap();
        state.events.var_set(0x4002, 4000).unwrap();
        run(&mut state, "CeladonCity_GameCorner_PrizeRoom_EventScript_TryGivePrize");
        assert_eq!(state.coins, 1000);
        assert!(state.bag.has(&core, tm24, 1));
        let shown = run(&mut state, "CeladonCity_GameCorner_PrizeRoom_EventScript_TryGivePrize");
        assert_eq!(state.coins, 1000, "1000 coins are not 4000");
        assert!(shown.contains(&label("CeladonCity_GameCorner_PrizeRoom_Text_NeedMoreCoins")));
        // A Pokemon prize: ABRA, level 9, 180 coins.
        state.coins = 200;
        state.events.var_set(0x4001, core.ids["SPECIES_ABRA"]).unwrap();
        state.events.var_set(0x4002, 180).unwrap();
        run(&mut state, "CeladonCity_GameCorner_PrizeRoom_EventScript_GiveAbra");
        assert_eq!(state.coins, 20);
        assert_eq!((state.party.len(), state.party[0].species, state.party[0].level), (1, core.ids["SPECIES_ABRA"], 9));
    }

    /// S-7: with no room in the BAG the ball stays and its flag stays clear, FireRed's two lines said ("Obtained the
    /// POTION!", "Too bad! The BAG is full..."); a hidden item likewise ("found one POTION!", the same refusal).
    #[test]
    fn a_full_bag_refuses_a_ball_and_a_hidden_item_in_firered_s_words() {
        let (field, core, actor_data) = (Data::source(), CoreData::source(), crate::actors::Data::source());
        let mut state = State::new(&core, 42, 1234);
        let (potion, antidote) = (core.ids["ITEM_POTION"], core.ids["ITEM_ANTIDOTE"]);
        let mut fillers: Vec<u16> = core.items.keys().copied().filter(|&i| i != 0 && i != potion && i != antidote && core.pocket(i) == Some(0)).collect();
        fillers.sort();
        assert!(fillers.len() >= state.bag.pockets[0].len());
        for (slot, item) in state.bag.pockets[0].iter_mut().zip(fillers) {
            (slot.item, slot.quantity) = (item, 1);
        }
        assert!(!state.bag.has_space(&core, potion, 1));
        let bag = items_held(&state);
        let forest = &actor_data.maps["viridian_forest"];
        let ball = forest.objects.iter().find(|o| o.script == "ViridianForest_EventScript_ItemPotion").unwrap();
        let (shown, strings, actors) = take_ball(&field, &core, &actor_data, &mut state, "viridian_forest", ball).unwrap();
        assert_eq!(shown, [field.labels["Text_ObtainedTheX"], field.labels["Text_TooBadBagFull"]]);
        assert_eq!(strings[1], "POTION");
        assert!(!state.events.flag_get(ball.flag) && actors.actors.iter().any(|a| a.object.local_id == ball.local_id && a.present), "it stays");
        let h = forest.hidden.iter().find(|h| h.item == "ITEM_POTION").unwrap();
        let (shown, _) = find_hidden(&field, &core, &mut state, h).unwrap();
        assert_eq!(shown, [field.labels["Text_FoundOneItem"], field.labels["Text_TooBadBagFull"]]);
        assert!(!state.events.flag_get(h.flag));
        assert_eq!(items_held(&state), bag, "nothing added");
    }

    /// S-7 on the first part's own maps: Viridian Forest's four balls (POKe BALL, ANTIDOTE, two POTIONs) and two hidden
    /// items (POTION, ANTIDOTE) go into the BAG, said with FireRed's pocket names, and after a save and a load none of
    /// them is there again. Route 1 has none (its clerk's POTION is his own giveitem). FireRed's std strings are the
    /// runner's (gStdStringPtrs).
    #[test]
    fn viridian_forest_s_items_are_picked_up_and_stay_gone_and_route_1_has_none() {
        let (field, core, actor_data) = (Data::source(), CoreData::source(), crate::actors::Data::source());
        let route1 = &actor_data.maps["route1"];
        assert!(route1.hidden.is_empty() && !route1.objects.iter().any(|o| o.graphics == "OBJ_EVENT_GFX_ITEM_BALL"));
        assert_eq!(core.text.std_strings.len(), 29);
        assert_eq!((core.text.std_strings[12].as_str(), core.text.std_strings[26].as_str()), ("POK\u{e9} BALLS", "POK\u{e9} BALLS POCKET"));
        let mut world = crate::World::load(&crate::game_data("world.json")).unwrap();
        let forest = &actor_data.maps["viridian_forest"];
        let mut state = State::new(&core, 42, 1234);
        let start = ["ITEM_POKE_BALL", "ITEM_ANTIDOTE", "ITEM_POTION"].map(|i| held(&core, &state, i));
        // Before: the four balls are there and the two hidden items can be found.
        let mut actors = crate::actors::Actors::default();
        actors.load(&actor_data, "viridian_forest", &state, &[]).unwrap();
        actors.sync(&mut world, &state);
        let balls: Vec<_> = forest.objects.iter().filter(|o| o.graphics == "OBJ_EVENT_GFX_ITEM_BALL").collect();
        assert_eq!(balls.len(), 4);
        assert!(balls.iter().all(|o| world.map("viridian_forest").npcs.iter().any(|n| n.local_id == o.local_id)));
        assert_eq!(world.map("viridian_forest").hidden.len(), 2);
        for o in &balls {
            let (_, strings, _) = take_ball(&field, &core, &actor_data, &mut state, "viridian_forest", o).unwrap();
            let pocket = if o.script.ends_with("PokeBall") { "POK\u{e9} BALLS POCKET" } else { "ITEMS POCKET" };
            assert_eq!(strings[2], pocket, "{}", o.script);
        }
        for h in &forest.hidden {
            find_hidden(&field, &core, &mut state, h).unwrap();
        }
        let now = ["ITEM_POKE_BALL", "ITEM_ANTIDOTE", "ITEM_POTION"].map(|i| held(&core, &state, i));
        assert_eq!([now[0] - start[0], now[1] - start[1], now[2] - start[2]], [1, 2, 3]);
        // A save and a load: the flags keep them gone.
        let state: State = serde_json::from_str(&serde_json::to_string(&state).unwrap()).unwrap();
        actors.load(&actor_data, "viridian_forest", &state, &[]).unwrap();
        actors.sync(&mut world, &state);
        assert!(balls.iter().all(|o| !world.map("viridian_forest").npcs.iter().any(|n| n.local_id == o.local_id)), "the balls stay gone");
        assert!(world.map("viridian_forest").hidden.is_empty(), "the hidden items too");
    }

    /// S-7 (SO-8): A on a hidden item's cell starts FireRed's hidden-item script, facing any way, at the player's
    /// height or for an item at height 0 (GetBackgroundEventAtPosition); not at another height, not with the story's
    /// scripts off, and not once its flag is set. Underfoot ones are not found so (the ITEMFINDER's).
    #[test]
    fn a_hidden_item_is_found_by_pressing_a_on_its_cell() {
        let (core, actor_data) = (CoreData::source(), crate::actors::Data::source());
        let mut world = crate::World::load(&crate::game_data("world.json")).unwrap();
        let mut state = State::new(&core, 42, 1234);
        let mut actors = crate::actors::Actors::default();
        actors.load(&actor_data, "viridian_forest", &state, &[]).unwrap();
        actors.sync(&mut world, &state);
        let h = world.map("viridian_forest").hidden.iter().find(|h| h.elevation != 0).cloned().unwrap();
        let press = |world: &crate::World, scripts: bool, elevation: u8| {
            let mut game = crate::Game::new(world, "viridian_forest");
            (game.field_scripts, game.elevation) = (scripts, elevation);
            game.interact_at(world, h.at);
            (game.pending_script.map(|s| s.0), game.pending_hidden)
        };
        assert_eq!(press(&world, true, h.elevation), (Some("EventScript_HiddenItemScript".into()), Some(h.clone())));
        assert_eq!(press(&world, true, h.elevation + 1), (None, None), "another height");
        assert_eq!(press(&world, false, h.elevation), (None, None), "story scripts off");
        state.events.flag_set(h.flag);
        actors.sync(&mut world, &state);
        assert_eq!(press(&world, true, h.elevation), (None, None), "found already");
        let gym = &actor_data.maps["viridian_gym"];
        actors.load(&actor_data, "viridian_gym", &state, &[]).unwrap();
        actors.sync(&mut world, &state);
        assert!(gym.hidden.iter().any(|h| h.underfoot) && world.map("viridian_gym").hidden.iter().all(|h| !h.underfoot));
    }


    /// GetProfOaksRatingMessageByCount (prof_pc.c 38-104), imported: below 10 the first text, each ten its own, all of
    /// Kanto but MEW complete unless MEW itself is caught, all of Kanto complete, any other count the first text again.
    #[test]
    fn oak_rates_the_pokedex_by_firered_s_thresholds() {
        let field = Data::source();
        let r = &field.rating;
        assert_eq!(r.below.len(), 15);
        assert_eq!(rating_text(r, 0, false), ("PokedexRating_Text_LessThan10", false));
        assert_eq!(rating_text(r, 9, false).0, "PokedexRating_Text_LessThan10");
        assert_eq!(rating_text(r, 10, false).0, "PokedexRating_Text_LessThan20");
        assert_eq!(rating_text(r, 149, false).0, "PokedexRating_Text_LessThan150");
        assert_eq!(rating_text(r, 150, false), ("PokedexRating_Text_Complete", true), "all but MEW");
        assert_eq!(rating_text(r, 150, true), ("PokedexRating_Text_LessThan150", false), "MEW does not count");
        assert_eq!(rating_text(r, 151, true), ("PokedexRating_Text_Complete", true));
        assert_eq!(rating_text(r, 152, false).0, "PokedexRating_Text_LessThan10");
        for (_, text) in &r.below {
            assert!(field.labels.contains_key(text), "{text} is a text of the archive");
        }
        // HasAllMons: all but MEW, LUGIA, HO-OH, CELEBI, JIRACHI, DEOXYS.
        let skipped = [151u16, 249, 250, 251, 385, 386];
        assert!(has_all_mons(|n| !skipped.contains(&n)));
        assert!(!has_all_mons(|n| n != 1 && !skipped.contains(&n)));
    }

    /// Cerulean House 4's WONDER NEWS berry man with no Wonder News saved (the game has no Mystery Gift):
    /// WonderNews_GetRewardInfo answers NEWS_REWARD_NONE and he says FireRed's "nothing entertaining" line, then the
    /// script ends.
    #[test]
    fn the_wonder_news_man_has_no_news_without_mystery_gift() {
        let field = Data::source();
        let core = crate::core::Data::source();
        let mut state = State::new(&core, 42, 1234);
        let mut vm = Vm::start(&field, "CeruleanCity_House4_EventScript_WonderNewsBerryMan").unwrap();
        let mut shown = Vec::new();
        let mut ended = false;
        for _ in 0..256 {
            match vm.run(&field, &core, &mut state, 64).unwrap() {
                Step::End => {
                    ended = true;
                    break;
                }
                Step::Host(Host::Message(a)) => shown.push(a),
                Step::Host(Host::Special { destination, .. }) => {
                    state.events.var_set(destination.unwrap_or(0x800d), 0).unwrap();
                }
                _ => {}
            }
        }
        assert!(ended, "the script ends");
        assert_eq!(shown, [field.labels["CeruleanCity_House4_Text_NothingEntertaining"]]);
    }

    /// Talks to Oak from RatePokedexOrTryGiveBalls (the lab's scene 6, from the POKeDEX on) to the script's end as the
    /// field runs it: the texts shown (by address). The field's own specials as the field answers them: GetPokedexCount's
    /// two counts, the quest log never recording.
    fn talk_to_oak(field: &Data, core: &crate::core::Data, state: &mut State) -> Vec<u32> {
        let mut vm = Vm::start(field, "PalletTown_ProfessorOaksLab_EventScript_RatePokedexOrTryGiveBalls").unwrap();
        let mut shown = Vec::new();
        for _ in 0..512 {
            match vm.run(field, core, state, 64).unwrap() {
                Step::End => return shown,
                Step::Host(Host::Message(a)) => shown.push(a),
                Step::Host(Host::Special { name, destination }) => {
                    if name == "GetPokedexCount" {
                        let (seen, caught) = (state.pokedex.count(false, false), state.pokedex.count(true, false));
                        state.events.var_set(0x8005, seen).unwrap();
                        state.events.var_set(0x8006, caught).unwrap();
                    }
                    state.events.var_set(destination.unwrap_or(0x800d), 0).unwrap();
                }
                _ => {}
            }
        }
        panic!("Oak's script did not end");
    }

    /// Runs a script of FireRed's to its end the way the field answers the National POKéDEX's specials (field_screen.rs: GetPokedexCount,
    /// IsNationalPokedexEnabled, EnableNationalPokedex), every other special giving 0: the texts shown and the places warped to.
    fn run_dex_script(field: &Data, core: &crate::core::Data, state: &mut State, label: &str) -> (Vec<u32>, Vec<[u8; 2]>) {
        let mut vm = Vm::start(field, label).unwrap();
        let (mut shown, mut warps) = (Vec::new(), Vec::new());
        for _ in 0..2048 {
            match vm.run(field, core, state, 64).unwrap() {
                Step::End => return (shown, warps),
                Step::Host(Host::Message(a)) => shown.push(a),
                Step::Host(Host::Warp { map, .. }) => warps.push(map),
                Step::Host(Host::Special { name, destination }) => {
                    let dest = destination.unwrap_or(0x800d);
                    match name.as_str() {
                        "GetPokedexCount" => {
                            let national = state.events.var_get(0x8004).unwrap() != 0;
                            let (seen, caught) = (state.pokedex.count(false, national), state.pokedex.count(true, national));
                            state.events.var_set(0x8005, seen).unwrap();
                            state.events.var_set(0x8006, caught).unwrap();
                            state.events.var_set(dest, u16::from(state.national_pokedex_enabled())).unwrap();
                        }
                        "IsNationalPokedexEnabled" => drop(state.events.var_set(dest, u16::from(state.national_pokedex_enabled())).unwrap()),
                        "EnableNationalPokedex" => state.enable_national_pokedex().unwrap(),
                        _ => drop(state.events.var_set(dest, 0).unwrap()),
                    }
                }
                _ => {}
            }
        }
        panic!("{label} did not end");
    }

    /// The National POKéDEX at 60 kinds, FireRed's own gate (D-134 AL-2): after the Hall of Fame, OAK meets the player outside his house
    /// (PalletTown_EventScript_OakRatingScene); with 59 kinds caught he only praises the effort and nothing opens; with 60 he leads the
    /// way to his lab, where the scene upgrades the POKéDEX (EnableNationalPokedex). Only after that do the eleven evolutions open.
    #[test]
    fn oak_gives_the_national_pokedex_at_sixty_kinds_and_not_at_fifty_nine() {
        let field = Data::source();
        let core = crate::core::Data::source();
        let (scene_var, lab_var, one_island) = (0x4050, 0x4055, 0x89B);
        let text = |l: &str| field.labels[l];
        for (kinds, gets) in [(59u16, false), (60, true)] {
            let mut state = State::new(&core, 5, 9);
            for species in 1..=kinds {
                state.pokedex.set_caught(species, 1).unwrap();
            }
            state.events.flag_set(one_island);
            // The Hall of Fame's own script readies the scene (VAR_MAP_SCENE_PALLET_TOWN_OAK 2) while the POKéDEX is still Kanto's.
            run_dex_script(&field, &core, &mut state, "EventScript_SetDefeatedEliteFourFlagsVars");
            assert_eq!(state.events.var_get(scene_var).unwrap(), 2, "{kinds}: OAK waits outside");
            let (shown, warps) = run_dex_script(&field, &core, &mut state, "PalletTown_EventScript_OakRatingScene");
            assert_eq!(state.events.var_get(scene_var).unwrap(), 3, "{kinds}: the scene is over either way");
            if !gets {
                assert!(shown.contains(&text("PalletTown_Text_CaughtXPuttingInHonestEffort")) && warps.is_empty(), "{kinds}");
                assert!(!state.national_pokedex_enabled() && state.events.var_get(lab_var).unwrap() != 7, "{kinds}: nothing opens");
                continue;
            }
            assert!(shown.contains(&text("PalletTown_Text_CaughtXImpressiveFollowMe")), "{kinds}");
            assert_eq!(warps.len(), 1, "into the lab");
            assert_eq!(state.events.var_get(lab_var).unwrap(), 7);
            assert!(!state.national_pokedex_enabled(), "not until the lab's scene");
            run_dex_script(&field, &core, &mut state, "PalletTown_ProfessorOaksLab_EventScript_NationalDexScene");
            assert!(state.national_pokedex_enabled(), "{kinds}: the POKéDEX is National");
            assert_eq!(state.events.var_get(lab_var).unwrap(), 8);
        }
        // Once on, the Hall of Fame does not ready the scene again.
        let mut state = State::new(&core, 5, 9);
        state.enable_national_pokedex().unwrap();
        run_dex_script(&field, &core, &mut state, "EventScript_SetDefeatedEliteFourFlagsVars");
        assert_eq!(state.events.var_get(scene_var).unwrap(), 0);
    }

    /// The diploma (hall-of-fame-pc-diploma): FireRed's game designer in the Celadon Condominiums asks to see a finished Kanto POKeDEX
    /// (HasAllKantoMons: every kind but MEW, tested by the script itself, not by the Hall of Fame) and only then congratulates and shows
    /// the diploma (`special ShowDiploma`). 149 of the 150 kinds he tests: his request and no diploma; all 150: the congratulation, then the diploma.
    #[test]
    fn the_designer_shows_the_diploma_only_for_a_finished_kanto_pokedex() {
        let field = Data::source();
        let core = crate::core::Data::source();
        let run = |caught: u16| {
            let mut state = State::new(&core, 5, 9);
            for species in 1..=caught {
                state.pokedex.set_caught(species, 1).unwrap();
            }
            let mut vm = Vm::start(&field, "CeladonCity_Condominiums_3F_EventScript_Designer").unwrap();
            let (mut shown, mut specials) = (Vec::new(), Vec::new());
            for _ in 0..512 {
                match vm.run(&field, &core, &mut state, 64).unwrap() {
                    Step::End => return (shown, specials),
                    Step::Host(Host::Message(a)) => shown.push(a),
                    Step::Host(Host::Special { name, destination }) => {
                        specials.push(name);
                        state.events.var_set(destination.unwrap_or(0x800d), 0).unwrap();
                    }
                    _ => {}
                }
            }
            panic!("the designer's script did not end");
        };
        let ask = field.labels["CeladonCity_Condominiums_3F_Text_ImGameDesignerShowMeFinishedPokedex"];
        let congratulate = field.labels["CeladonCity_Condominiums_3F_Text_CompletedPokedexCongratulations"];
        let (shown, specials) = run(149);
        assert_eq!(shown, [ask], "149 kinds: he asks to see a finished POKeDEX");
        assert!(!specials.iter().any(|s| s == "ShowDiploma"), "no diploma yet");
        let (shown, specials) = run(150);
        assert_eq!(shown, [congratulate], "all 150 (no MEW needed): the congratulation");
        assert_eq!(specials.iter().filter(|s| *s == "ShowDiploma").count(), 1, "and the diploma, once");
    }

    /// AL-4a, AL-4b through the Hall of Fame's own script (EventScript_SetDefeatedEliteFourFlagsVars): under FireRed original and under Modern
    /// the MYSTICTICKET and the AURORATICKET are in the Bag afterwards, once (a second Hall of Fame gives no more), not before.
    #[test]
    fn the_two_tickets_come_into_the_bag_with_the_hall_of_fame() {
        let field = Data::source();
        let core = crate::core::Data::source();
        let (mystic, aurora) = (core.ids["ITEM_MYSTIC_TICKET"], core.ids["ITEM_AURORA_TICKET"]);
        for rules in [crate::core::Rules::firered(), crate::core::Rules::modern()] {
            let mut state = State::new(&core, 5, 9);
            state.rules = Some(rules);
            assert!(!state.bag.has(&core, mystic, 1) && !state.bag.has(&core, aurora, 1), "not before");
            run_dex_script(&field, &core, &mut state, "EventScript_SetDefeatedEliteFourFlagsVars");
            assert!(state.bag.has(&core, mystic, 1) && state.bag.has(&core, aurora, 1), "{rules:?}: both after");
            // BUG-dfcffbc5: with the tickets come the ships' flags (FLAG_ENABLE_SHIP_NAVEL_ROCK, _BIRTH_ISLAND) and the received flags: without them Vermilion's sailor never offers the islands
            assert!([0x84A, 0x84B, 0x2A7, 0x2A8].iter().all(|f| state.events.flag_get(*f)), "{rules:?}: the ships' flags come with the tickets");
            run_dex_script(&field, &core, &mut state, "EventScript_SetDefeatedEliteFourFlagsVars");
            let count = |item| state.bag.pockets.iter().flatten().filter(|s| s.item == item).map(|s| s.quantity).sum::<u16>();
            assert_eq!((count(mystic), count(aurora)), (1, 1), "{rules:?}: once");
        }
    }

    /// The four specials of Oak's rating (the first part's script coverage): with only the starter caught he asks after the team
    /// (no rating); with two kinds caught he rates the POKeDEX in FireRed's words; with only the starter, no POKe BALL
    /// and Route 22's rival met, he gives five POKe BALLS.
    #[test]
    fn oak_rates_the_pokedex_or_gives_balls() {
        let field = Data::source();
        let core = crate::core::Data::source();
        let ball = core.ids["ITEM_POKE_BALL"];
        let rating = field.labels["PokedexRating_Text_LessThan10"];
        let fresh = |kinds: &[&str], balls: u16| {
            let mut state = State::new(&core, 42, 1234);
            for k in kinds {
                state.pokedex.set_caught(core.ids[*k], 1).unwrap();
            }
            for slot in state.bag.pockets.iter_mut().flatten() {
                if slot.item == ball {
                    *slot = crate::core::Slot::default();
                }
            }
            if balls > 0 {
                let State { bag, events, .. } = &mut state;
                assert!(bag.add(&core, events, ball, balls));
            }
            state
        };
        let held = |state: &State| state.bag.pockets.iter().flatten().filter(|s| s.item == ball).map(|s| s.quantity).sum::<u16>();
        // Only the starter, with POKe BALLS: no rating.
        let mut state = fresh(&["SPECIES_BULBASAUR"], 5);
        let shown = talk_to_oak(&field, &core, &mut state);
        assert!(!shown.is_empty() && !shown.contains(&rating), "{shown:?}");
        // Two kinds: FireRed's rating for fewer than ten, not complete.
        let mut state = fresh(&["SPECIES_BULBASAUR", "SPECIES_PIDGEY"], 5);
        let shown = talk_to_oak(&field, &core, &mut state);
        assert!(shown.contains(&rating), "{shown:?}");
        assert_eq!(state.events.var_get(0x800d).unwrap(), 0, "not complete");
        // Only the starter, no POKe BALL, Route 22's rival met (VAR_MAP_SCENE_ROUTE22 >= 2, read from the script's own
        // compare): five POKe BALLS.
        let at = field.labels["PalletTown_ProfessorOaksLab_EventScript_PlayerOutOfBalls"] as usize;
        assert_eq!(field.handlers[field.bytes[at] as usize], "ScrCmd_compare_var_to_value");
        let route22 = u16::from_le_bytes([field.bytes[at + 1], field.bytes[at + 2]]);
        let mut state = fresh(&["SPECIES_BULBASAUR"], 0);
        state.events.var_set(route22, 2).unwrap();
        let shown = talk_to_oak(&field, &core, &mut state);
        assert!(shown.contains(&field.labels["PalletTown_ProfessorOaksLab_Text_ReceivedFivePokeBalls"]), "{shown:?}");
        assert_eq!(held(&state), 5);
    }


    /// Buys MAGIKARP from Route 4 Center's seller as the field runs the script: YES to buying, NO to a nickname, the
    /// player a boy. The texts shown (by address) and the strings at the end.
    fn buy_magikarp(field: &Data, core: &crate::core::Data, state: &mut State) -> (Vec<u32>, [String; 3]) {
        let mut vm = Vm::start(field, "Route4_PokemonCenter_1F_EventScript_MagikarpSalesman").unwrap();
        let (mut shown, mut answers) = (Vec::new(), 0);
        for _ in 0..512 {
            match vm.run(field, core, state, 64).unwrap() {
                Step::End => return (shown, vm.strings.clone()),
                Step::Host(Host::Message(a)) => shown.push(a),
                Step::Host(Host::PlayerGender) => {
                    state.events.var_set(0x800d, 0).unwrap();
                }
                Step::Host(Host::Choice(Request::YesNo { .. })) => {
                    state.events.var_set(0x800d, u16::from(answers == 0)).unwrap();
                    answers += 1;
                }
                Step::Host(Host::Special { destination, .. }) => {
                    state.events.var_set(destination.unwrap_or(0x800d), 0).unwrap();
                }
                _ => {}
            }
        }
        panic!("the seller's script did not end");
    }

    /// MAGIKARP's seller with the team full: the MAGIKARP goes to the PC as SendMonToPC sends it, and FireRed's line says
    /// where (bufferboxname). With the open box's room: "sent to BOX1". With the open box full: it goes to the next box
    /// and FireRed says the box was full, naming the box it was last sent to (GetPCBoxToSendMon) and the one it went to,
    /// once (ShouldShowBoxWasFullMessage). Money goes down by 500 each time.
    #[test]
    fn magikarp_s_seller_sends_to_the_pc_when_the_team_is_full() {
        let field = Data::source();
        let core = crate::core::Data::source();
        let (magikarp, rattata) = (core.ids["SPECIES_MAGIKARP"], core.ids["SPECIES_RATTATA"]);
        let fresh = || {
            let mut state = State::new(&core, 42, 1234);
            state.money = 1000;
            while state.party.len() < 6 {
                let mon = crate::core::Pokemon::create(&core, &mut state.rng, rattata, 5, 31, Some(0), crate::core::OtId::Player, 1).unwrap();
                state.party.push(mon);
            }
            state
        };
        let in_box = |state: &State, b: usize| state.storage.boxes[b].iter().flatten().filter(|m| m.species == magikarp).count();
        // The open box has room.
        let mut state = fresh();
        assert_eq!(state.storage.names[0], "BOX1", "FireRed's box name");
        let (shown, strings) = buy_magikarp(&field, &core, &mut state);
        assert_eq!((in_box(&state, 0), state.money), (1, 500));
        assert_eq!(strings[0], "BOX1");
        assert!(shown.contains(&field.labels["Text_MonSentToBoxInSomeonesPC"]), "{shown:?}");
        // The open box is full: the next one, and the line that the box was full.
        let mut state = fresh();
        let filler = state.party[0].clone();
        for slot in state.storage.boxes[0].iter_mut() {
            *slot = Some(filler.clone().into());
        }
        let (shown, strings) = buy_magikarp(&field, &core, &mut state);
        assert_eq!((in_box(&state, 1), state.money), (1, 500));
        assert_eq!((strings[0].as_str(), strings[2].as_str()), ("BOX2", "BOX1"), "sent to BOX2, BOX1 was full");
        assert!(shown.contains(&field.labels["Text_MonSentToBoxSomeonesBoxFull"]), "{shown:?}");
        assert!(state.events.flag_get(crate::core::FLAG_SHOWN_BOX_WAS_FULL_MESSAGE), "said once");
    }

    /// A box never renamed is FireRed's BOX1 to BOX14; a save from before held "Box n" for it and gets FireRed's, a name
    /// the player gave is kept.
    #[test]
    fn a_box_never_renamed_has_firered_s_name() {
        let mut storage = crate::core::PokemonStorage::default();
        assert_eq!((storage.names[0].as_str(), storage.names[13].as_str()), ("BOX1", "BOX14"));
        storage.names[2] = "Box 3".into();
        storage.names[3] = "FISH".into();
        storage.names[4] = "Box 9".into();
        storage.firered_box_names();
        assert_eq!((storage.names[2].as_str(), storage.names[3].as_str(), storage.names[4].as_str()), ("BOX3", "FISH", "Box 9"));
    }
    /// R-4: the Department Store's roof, as the scripts run on the runner. The vending machine sells FRESH WATER (200), SODA POP (300) and
    /// LEMONADE (350) for the money, one can for each A, and says so when the money is short; the THIRSTY girl takes a drink the player has
    /// for the TM that is hers (FRESH WATER for TM16, SODA POP for TM20, LEMONADE for TM33), once each, and the TM kept in her flag.
    #[test]
    fn the_roof_s_vending_machine_sells_and_the_thirsty_girl_pays_a_tm_for_each_drink() {
        let field = Data::source();
        let core = crate::core::Data::source();
        let mut state = State::new(&core, 42, 1234);
        let id = |name: &str| core.ids[name];
        // Runs a script, answering every list with the next of `answers` (the row; YES is 1 for the question, row numbers for a list).
        let run = |state: &mut State, label: &str, answers: &[u16]| {
            let mut vm = Vm::start(&field, label).unwrap();
            let mut answers = answers.iter();
            for _ in 0..400 {
                match vm.run(&field, &core, state, 32).unwrap() {
                    Step::End => return,
                    Step::Host(Host::Choice(_)) => { state.events.var_set(0x800D, *answers.next().expect("the script asked a list the test has no answer for")).unwrap(); }
                    // As the field answers it while no quest log plays back (field_screen.rs).
                    Step::Host(Host::Special { name, .. }) if name == "GetQuestLogState" => { state.events.var_set(0x800D, 0).unwrap(); }
                    _ => {}
                }
            }
            panic!("{label} did not end");
        };
        let machine = "CeladonCity_DepartmentStore_Roof_EventScript_VendingMachine";
        let girl = "CeladonCity_DepartmentStore_Roof_EventScript_ThirstyGirl";
        state.money = 1000;
        // FRESH WATER, SODA POP, LEMONADE (rows 0, 1, 2), then CANCEL (row 3).
        run(&mut state, machine, &[0, 1, 2, 3]);
        assert_eq!(state.money, 1000 - 200 - 300 - 350);
        for drink in ["ITEM_FRESH_WATER", "ITEM_SODA_POP", "ITEM_LEMONADE"] {
            assert!(state.bag.has(&core, id(drink), 1) && !state.bag.has(&core, id(drink), 2), "{drink}");
        }
        // 150 is short for a LEMONADE (350): nothing is sold, the money stays.
        run(&mut state, machine, &[2]);
        assert_eq!((state.money, state.bag.has(&core, id("ITEM_LEMONADE"), 2)), (150, false));
        // With all three drinks the first list has FRESH WATER, SODA POP, LEMONADE and the way out: she asks (YES), FRESH WATER (row 0)
        // pays TM16 and the drink is gone; the next time the list is SODA POP and LEMONADE.
        run(&mut state, girl, &[1, 0]);
        assert!(state.bag.has(&core, id("ITEM_TM16"), 1) && !state.bag.has(&core, id("ITEM_FRESH_WATER"), 1));
        assert!(state.events.flag_get(0x296));
        run(&mut state, girl, &[1, 1]);
        assert!(state.bag.has(&core, id("ITEM_TM33"), 1) && !state.bag.has(&core, id("ITEM_LEMONADE"), 1) && state.bag.has(&core, id("ITEM_SODA_POP"), 1));
        run(&mut state, girl, &[1, 0]);
        assert!(state.bag.has(&core, id("ITEM_TM20"), 1) && !state.bag.has(&core, id("ITEM_SODA_POP"), 1));
        // A drink she was paid for already is not paid again: she is not thirsty after all, the drink stays.
        state.money = 1000;
        run(&mut state, machine, &[0, 3]);
        run(&mut state, girl, &[1, 0]);
        assert!(state.bag.has(&core, id("ITEM_FRESH_WATER"), 1) && state.bag.has(&core, id("ITEM_TM16"), 1) && !state.bag.has(&core, id("ITEM_TM16"), 2));
    }

    /// The Cape Brink tutor's script (data/scripts/move_tutors.inc 402-465) as the field runs it with `state`: YES to every question. Returns whether the
    /// party menu was asked for a lesson (ChooseMonForMoveTutor) with VAR_0x8005 and STR_VAR_2 then; the lesson itself is the screen's (item_flow.rs), so
    /// `taught` plays it: it gives the tutor's move to the slot and answers TRUE, as the screen does.
    fn visit_cape_brink(field: &Data, core: &crate::core::Data, state: &mut State, taught: Option<usize>) -> Option<(u16, String)> {
        let mut vm = Vm::start(field, "TwoIsland_CapeBrink_House_EventScript_StarterTutor").unwrap();
        let mut asked = None;
        for _ in 0..512 {
            match vm.run(field, core, state, 64).unwrap() {
                Step::End => return asked,
                Step::Host(Host::Choice(Request::YesNo { .. })) => {
                    state.events.var_set(0x800d, 1).unwrap();
                }
                Step::Host(Host::Special { name, .. }) if name == "ChooseMonForMoveTutor" => {
                    let tutor = state.events.var_get(0x8005).unwrap();
                    asked = Some((tutor, vm.strings[1].clone()));
                    if let Some(slot) = taught {
                        let mv = core.tutor_move(usize::from(tutor)).unwrap();
                        // A full set forgets its first move, as the player's answer on the lesson screen does (a level 50 starter knows four).
                        if crate::learn::give_move(core, &mut state.party[slot], mv).unwrap().is_none() {
                            crate::learn::give_move_replacing_first(core, &mut state.party[slot], mv).unwrap();
                        }
                        state.events.var_set(0x800d, 1).unwrap();
                    } else {
                        state.events.var_set(0x800d, 0).unwrap();
                    }
                }
                Step::Host(Host::Special { destination, .. }) => {
                    state.events.var_set(destination.unwrap_or(0x800d), 0).unwrap();
                }
                _ => {}
            }
        }
        panic!("the tutor's script did not end");
    }
    /// A Pokemon of `kind` at friendship 255 in the party.
    fn brink_mon(core: &crate::core::Data, state: &mut State, kind: &str) -> usize {
        let mut mon = crate::core::Pokemon::create(core, &mut state.rng, core.ids[kind], 50, 31, Some(0), crate::core::OtId::Player, 1).unwrap();
        mon.friendship = 255;
        state.party.push(mon);
        state.party.len() - 1
    }

    /// SV-16 (FireRed original): the tutor's own rule through his real script. A SCEPTILE at friendship 255 is refused (his script never asks for a
    /// lesson: the lead is not VENUSAUR, CHARIZARD or BLASTOISE); a VENUSAUR at 254 is refused; a VENUSAUR at 255 is offered FRENZY PLANT (tutor 15) and,
    /// taught, sets FLAG_TUTOR_FRENZY_PLANT; after it the same VENUSAUR is refused (once each) and a VENUSAUR that is not the lead is not looked at.
    #[test]
    pub(crate) fn the_cape_brink_tutor_of_firered_original_refuses_a_sceptile() {
        let field = Data::source();
        let core = crate::core::Data::source();
        let fresh = || {
            let mut state = State::new(&core, 42, 1234);
            state.rules = Some(crate::core::Rules::firered());
            state
        };
        let mut state = fresh();
        let sceptile = brink_mon(&core, &mut state, "SPECIES_SCEPTILE");
        assert_eq!(visit_cape_brink(&field, &core, &mut state, Some(sceptile)), None, "a SCEPTILE is no one's of FireRed");
        assert!(!state.events.flag_get(crate::core::FLAG_TUTOR_FRENZY_PLANT) && state.party[sceptile].moves.iter().all(|m| *m != core.ids["MOVE_FRENZY_PLANT"]));
        let mut state = fresh();
        let venusaur = brink_mon(&core, &mut state, "SPECIES_VENUSAUR");
        state.party[venusaur].friendship = 254;
        assert_eq!(visit_cape_brink(&field, &core, &mut state, Some(venusaur)), None, "friendship is exactly 255");
        state.party[venusaur].friendship = 255;
        let asked = visit_cape_brink(&field, &core, &mut state, Some(venusaur));
        assert_eq!(asked, Some((15, "FRENZY PLANT".to_string())));
        assert!(state.events.flag_get(crate::core::FLAG_TUTOR_FRENZY_PLANT) && state.party[venusaur].moves.contains(&core.ids["MOVE_FRENZY_PLANT"]));
        state.events.flag_clear(2); // FLAG_TEMP_2: a new visit
        assert_eq!(visit_cape_brink(&field, &core, &mut state, Some(venusaur)), None, "each move is taught once");
        // Only the lead counts: a VENUSAUR behind a SCEPTILE is not offered the move, and the player picks no one.
        let mut state = fresh();
        brink_mon(&core, &mut state, "SPECIES_SCEPTILE");
        let behind = brink_mon(&core, &mut state, "SPECIES_BLASTOISE");
        assert_eq!(visit_cape_brink(&field, &core, &mut state, Some(behind)), None);
        assert!(!state.events.flag_get(crate::core::FLAG_TUTOR_HYDRO_CANNON));
    }

    /// SV-17 (Modern): the same script, the same player: a SCEPTILE is taught FRENZY PLANT once, wherever it stands in the party (the screen asks which
    /// Pokemon; here the lesson is played into the slot the player chose). The three flags and the last (FLAG_LEARNED_ALL_MOVES_AT_CAPE_BRINK) come as
    /// FireRed sets them: each move's flag at its lesson, the last when the third is taught.
    #[test]
    pub(crate) fn the_cape_brink_tutor_of_modern_teaches_a_sceptile_frenzy_plant_again() {
        let field = Data::source();
        let core = crate::core::Data::source();
        let mut state = State::new(&core, 42, 1234);
        assert!(state.rules().ultimate_finals());
        let first = crate::core::Pokemon::create(&core, &mut state.rng, core.ids["SPECIES_RATTATA"], 5, 31, Some(0), crate::core::OtId::Player, 1).unwrap();
        state.party.push(first);
        let sceptile = brink_mon(&core, &mut state, "SPECIES_SCEPTILE");
        let (offer_tutor, offer_slot, _) = state.cape_brink_offer(&core).unwrap();
        assert_eq!((offer_tutor, offer_slot), (15, sceptile), "the first of the party that qualifies, not the lead");
        assert_eq!(visit_cape_brink(&field, &core, &mut state, Some(sceptile)), Some((15, "FRENZY PLANT".to_string())));
        assert!(state.events.flag_get(crate::core::FLAG_TUTOR_FRENZY_PLANT) && state.party[sceptile].moves.contains(&core.ids["MOVE_FRENZY_PLANT"]));
        assert!(!state.events.flag_get(crate::core::FLAG_LEARNED_ALL_MOVES_AT_CAPE_BRINK));
        state.events.flag_clear(2); // FLAG_TEMP_2: a new visit
        // TUTORS AGAIN (Modern): the lesson's flag reads as unset, so the same SCEPTILE is offered it again, as often as he likes.
        assert!(state.cape_brink_offer(&core).is_some());
        assert_eq!(visit_cape_brink(&field, &core, &mut state, Some(sceptile)), Some((15, "FRENZY PLANT".to_string())), "the SCEPTILE is offered it again");
        // The other two moves go to the other two lines' finals (the offer is the first of the party that qualifies, so the SCEPTILE leaves); he never ends.
        state.party.remove(sceptile);
        let (blaziken, swampert) = (brink_mon(&core, &mut state, "SPECIES_BLAZIKEN"), brink_mon(&core, &mut state, "SPECIES_SWAMPERT"));
        state.events.flag_clear(2);
        assert_eq!(visit_cape_brink(&field, &core, &mut state, Some(blaziken)).map(|a| a.0), Some(16));
        state.party.remove(blaziken);
        let swampert = swampert - 1;
        state.events.flag_clear(2);
        assert_eq!(visit_cape_brink(&field, &core, &mut state, Some(swampert)).map(|a| a.0), Some(17));
        assert!(!state.script_flag(crate::core::FLAG_LEARNED_ALL_MOVES_AT_CAPE_BRINK), "he is never done under Modern");
        // Friendship below 255 is refused under Modern too.
        let mut state = State::new(&core, 42, 1234);
        let low = brink_mon(&core, &mut state, "SPECIES_MEGANIUM");
        state.party[low].friendship = 200;
        assert!(state.cape_brink_offer(&core).is_none());
    }
    /// TUTORS AGAIN (the owner, 0.17.2): every move tutor teaches any number of times under Modern; under FireRed original each teaches once. The MEGA PUNCH tutor
    /// of Route 4, through his real script: a lesson twice under Modern, once and then "taught" under FireRed.
    #[test]
    pub(crate) fn the_mega_punch_tutor_teaches_twice_under_modern_and_once_under_firered() {
        let field = Data::source();
        let core = crate::core::Data::source();
        let lessons = |rules: crate::core::Rules| {
            let mut state = State::new(&core, 42, 1234);
            state.rules = Some(rules);
            let mut count = 0;
            for _ in 0..2 {
                let mut vm = Vm::start(&field, "Route4_EventScript_MegaPunchTutor").unwrap();
                let mut ended = false;
                for _ in 0..512 {
                    match vm.run(&field, &core, &mut state, 64).unwrap() {
                        Step::End => {
                            ended = true;
                            break;
                        }
                        Step::Host(Host::Choice(Request::YesNo { .. })) => {
                            state.events.var_set(0x800d, 1).unwrap();
                        }
                        Step::Host(Host::Special { name, .. }) if name == "ChooseMonForMoveTutor" => {
                            count += 1;
                            state.events.var_set(0x800d, 1).unwrap();
                        }
                        Step::Host(Host::Special { destination, .. }) => {
                            state.events.var_set(destination.unwrap_or(0x800d), 0).unwrap();
                        }
                        _ => {}
                    }
                }
                assert!(ended, "the tutor's script ends");
            }
            count
        };
        assert_eq!(lessons(crate::core::Rules::modern()), 2, "Modern: taught twice");
        assert_eq!(lessons(crate::core::Rules::firered()), 1, "FireRed original: taught once, refused the second time");
    }
    /// The Move Reminder on Two Island (TwoIsland_House_EventScript_MoveManiac) through his real script, both presets: he asks for 2 TINYMUSHROOMs,
    /// `ChooseMonForMoveRelearner` and `TeachMoveRelearnerMove` run, and the mushrooms are handed over only after a move was learned (VAR_0x8004 = 1);
    /// a list left with nothing learned takes nothing and asks again, and B on the chooser ends it.
    #[test]
    fn the_move_maniac_takes_two_tiny_mushrooms_only_after_a_move_is_taught() {
        let field = Data::source();
        let core = crate::core::Data::source();
        for rules in [crate::core::Rules::modern(), crate::core::Rules::firered()] {
            for learn in [true, false] {
                let mut state = State::new(&core, 42, 1234);
                state.rules = Some(rules.clone());
                let mut mon = crate::core::Pokemon::create(&core, &mut state.rng, core.ids["SPECIES_CHARMANDER"], 30, 31, Some(0), crate::core::OtId::Player, 1).unwrap();
                mon.moves = [core.ids["MOVE_SCRATCH"], 0, 0, 0];
                let can = crate::learn::relearnable(&core, &mon);
                assert!(!can.contains(&core.ids["MOVE_SCRATCH"]) && can.len() >= 3, "a level 30 CHARMANDER knowing SCRATCH can remember its level-up moves: {can:?}");
                state.party.push(mon);
                let tiny = core.ids["ITEM_TINY_MUSHROOM"];
                assert!(state.bag.add(&core, &mut state.events, tiny, 2));
                let mut vm = Vm::start(&field, "TwoIsland_House_EventScript_MoveManiac").unwrap();
                let (mut choosers, mut lists, mut ended) = (0, 0, false);
                for _ in 0..1024 {
                    match vm.run(&field, &core, &mut state, 64).unwrap() {
                        Step::End => {
                            ended = true;
                            break;
                        }
                        Step::Host(Host::Choice(Request::YesNo { .. })) => {
                            state.events.var_set(0x800d, 1).unwrap();
                        }
                        Step::Host(Host::Special { name, .. }) if name == "ChooseMonForMoveRelearner" => {
                            choosers += 1;
                            // The first time slot 0 is chosen (the screen answers the slot and how many moves it can remember); the second, B.
                            if choosers == 1 {
                                state.events.var_set(0x8004, 0).unwrap();
                                state.events.var_set(0x8005, crate::learn::relearnable(&core, &state.party[0]).len() as u16).unwrap();
                            } else {
                                state.events.var_set(0x8004, 7).unwrap();
                            }
                        }
                        Step::Host(Host::Special { name, .. }) if name == "TeachMoveRelearnerMove" => {
                            lists += 1;
                            if learn {
                                let mv = crate::learn::relearnable(&core, &state.party[0])[0];
                                crate::learn::give_move(&core, &mut state.party[0], mv).unwrap();
                                state.events.var_set(0x8004, 1).unwrap();
                            } else {
                                state.events.var_set(0x8004, 0).unwrap();
                            }
                        }
                        Step::Host(Host::Special { destination, .. }) => {
                            state.events.var_set(destination.unwrap_or(0x800d), 0).unwrap();
                        }
                        _ => {}
                    }
                }
                assert!(ended, "his script ends ({rules:?}, learn {learn})");
                assert_eq!(lists, 1, "the list is shown once");
                assert_eq!(choosers, if learn { 1 } else { 2 }, "after a move is taught he is done; with none taught he asks again");
                assert_eq!(state.bag.has(&core, tiny, 2), !learn, "the mushrooms go only after a move is taught ({rules:?})");
            }
        }
    }
}

/// The script commands that had no arm (0.18.2 script-commands-rest): each is run on its own, written into the script archive after the
/// real scripts with the operands FireRed's macro writes (asm/macros/event.inc), and its effect read from what the runner answers.
#[cfg(test)]
mod rest_tests {
    /// AUDIO-CENSUS must-fix 5: a script's `warp` plays SE_EXIT as it fades the screen (DoWarp); `warpsilent` (DoDiveWarp), the teleport and the spin-in
    /// make their own sound or none.
    #[test]
    fn a_scripts_warp_plays_the_exit_sound_and_the_silent_one_does_not() {
        for (name, how, exit) in [("warp", WarpHow::Plain, true), ("warpsilent", WarpHow::Silent, false), ("warpteleport", WarpHow::Teleport, false), ("warpspinenter", WarpHow::SpinEnter, false)] {
            assert_eq!(WarpHow::of(name), how, "{name}");
            assert_eq!(how.plays_exit(), exit, "{name}");
        }
    }

    use super::*;
    use crate::core::State;

    /// Runs `name` with `operands`, then `then` (more bytes), then `end`; returns the first thing the runner answers, the machine and the
    /// state. A half is two bytes, little-endian; a variable operand below 0x4000 is its own value.
    fn run_one(name: &str, operands: &[u8], then: &[u8]) -> (Result<Step, String>, Vm, State, Data) {
        let core = crate::core::Data::source();
        run_with(name, operands, then, State::new(&core, 42, 1234))
    }
    fn run_with(name: &str, operands: &[u8], then: &[u8], mut state: State) -> (Result<Step, String>, Vm, State, Data) {
        let mut field = Data::source();
        let core = crate::core::Data::source();
        let op = |n: &str| field.handlers.iter().position(|h| h.strip_prefix("ScrCmd_") == Some(n)).unwrap_or_else(|| panic!("no {n}")) as u8;
        let (cmd, end) = (op(name), op("end"));
        let at = field.bytes.len() as u32;
        field.bytes.push(cmd);
        field.bytes.extend_from_slice(operands);
        field.bytes.extend_from_slice(then);
        field.bytes.push(end);
        let mut vm = Vm::start(&field, "EventScript_Return").unwrap();
        vm.pc = Some(at);
        let step = vm.run(&field, &core, &mut state, 8);
        (step, vm, state, field)
    }
    fn host(step: Result<Step, String>) -> Host {
        match step.unwrap() {
            Step::Host(h) => h,
            Step::End => panic!("the script ended with nothing asked"),
            Step::Budget => panic!("budget"),
        }
    }
    fn half(v: u16) -> [u8; 2] {
        v.to_le_bytes()
    }
    fn word(v: u32) -> [u8; 4] {
        v.to_le_bytes()
    }
    fn ended(name: &str, operands: &[u8]) -> (Vm, State) {
        let (step, vm, state, _) = run_one(name, operands, &[]);
        assert!(matches!(step, Ok(Step::End)), "{name}: ran to the end with its operands read: {:?}", step.err());
        (vm, state)
    }

    #[test]
    fn warpteleport_and_warpspinenter_warp_with_their_own_arrivals() {
        for name in ["warpteleport", "warpspinenter"] {
            let ops = [&[3u8, 4, 0xFF][..], &half(5), &half(6)].concat();
            let Host::Warp { map, warp_id, x, y, how } = host(run_one(name, &ops, &[]).0) else { panic!("{name}") };
            assert_eq!((map, warp_id, x, y), ([3, 4], 0xFF, 5, 6), "{name}");
            assert_eq!(how, if name == "warpteleport" { WarpHow::Teleport } else { WarpHow::SpinEnter });
        }
    }

    #[test]
    fn warphole_falls_to_the_named_map_or_the_one_setholewarp_fixed() {
        assert!(matches!(host(run_one("warphole", &[7, 8], &[]).0), Host::HoleWarp { map: Some([7, 8]) }));
        assert!(matches!(host(run_one("warphole", &[0xFF, 0xFF], &[]).0), Host::HoleWarp { map: None }));
    }

    #[test]
    fn setholewarp_and_setdivewarp_fix_the_map_of_the_next_fall_and_dive() {
        for (name, hole) in [("setholewarp", true), ("setdivewarp", false)] {
            let ops = [&[9u8, 10, 0xFF][..], &half(1), &half(2)].concat();
            let Host::FixedWarp { hole: h, map } = host(run_one(name, &ops, &[]).0) else { panic!("{name}") };
            assert_eq!((h, map), (hole, [9, 10]), "{name}");
        }
    }

    #[test]
    fn messageautoscroll_shows_its_text() {
        assert!(matches!(host(run_one("messageautoscroll", &word(0x1234), &[]).0), Host::Message(0x1234)));
    }

    #[test]
    fn braillemessage_and_getbraillestringwidth_ask_for_the_text_at_their_address() {
        assert!(matches!(host(run_one("braillemessage", &word(0x1234), &[]).0), Host::BrailleMessage(0x1234)));
        assert!(matches!(host(run_one("getbraillestringwidth", &word(0x1234), &[]).0), Host::BrailleWidth(0x1234)));
    }

    #[test]
    fn addpcitem_puts_the_item_in_the_pc_and_checkpcitem_asks_for_that_many() {
        let core = crate::core::Data::source();
        let ops = [&half(4)[..], &half(2)].concat();
        let (step, _, state, _) = run_with("addpcitem", &ops, &[], State::new(&core, 42, 1234));
        assert!(matches!(step, Ok(Step::End)));
        assert_eq!(state.events.var_get(0x800d), Ok(1));
        assert!(state.pc_has(4, 2) && !state.pc_has(4, 3));
        let mut state = state;
        for (asked, want) in [(2u16, 1u16), (3, 0)] {
            let ops = [&half(4)[..], &half(asked)].concat();
            let (step, _, next, _) = run_with("checkpcitem", &ops, &[], state);
            assert!(matches!(step, Ok(Step::End)));
            assert_eq!(next.events.var_get(0x800d), Ok(want), "asked for {asked}");
            state = next;
        }
    }

    #[test]
    fn setberrytree_and_the_lift_menu_commands_read_their_operands_and_do_nothing() {
        ended("setberrytree", &[1, 2, 3]);
        ended("addelevmenuitem", &[1, 2, 0, 3, 0, 4, 0]);
        ended("showelevmenu", &[]);
    }

    #[test]
    fn setmonmetlocation_sets_the_place_a_pokemon_was_met_by_its_map_section() {
        let core = crate::core::Data::source();
        let field = Data::source();
        let mut state = State::new(&core, 42, 1234);
        let mon = crate::core::Pokemon::create(&core, &mut state.rng.clone(), core.ids["SPECIES_PIDGEY"], 10, 15, Some(1), crate::core::OtId::Player, 1).unwrap();
        state.party.push(mon);
        let sections = &field.map_sections;
        assert_eq!((sections[0x58].as_str(), sections[0x8F].as_str()), ("MAPSEC_PALLET_TOWN", "MAPSEC_ONE_ISLAND"), "KANTO_MAPSEC_START and SEVII_MAPSEC_START");
        let at = |slot: u16, place: u8, state: State| run_with("setmonmetlocation", &[&half(slot)[..], &[place]].concat(), &[], state).2;
        let state = at(0, 0x58, state);
        assert_eq!(state.party[0].met_place.as_deref(), Some("MAPSEC_PALLET_TOWN"));
        let state = at(0, 0xFE, state);
        assert_eq!(state.party[0].met_place.as_deref(), Some("METLOC_IN_GAME_TRADE"));
        let state = at(5, 0x59, state);
        assert_eq!(state.party[0].met_place.as_deref(), Some("METLOC_IN_GAME_TRADE"), "a slot past the party changes nothing");
    }

    #[test]
    fn trywondercardscript_goes_on_with_no_card() {
        ended("trywondercardscript", &[]);
    }

    /// gotobeatenscript: the script goes on at the address the battle's command kept, not at the command after it.
    #[test]
    fn gotobeatenscript_goes_to_the_script_the_battle_kept() {
        let mut field = Data::source();
        let core = crate::core::Data::source();
        let op = |f: &Data, n: &str| f.handlers.iter().position(|h| h.strip_prefix("ScrCmd_") == Some(n)).unwrap() as u8;
        let (beaten, message, end) = (op(&field, "gotobeatenscript"), op(&field, "message"), op(&field, "end"));
        let target = field.bytes.len() as u32;
        field.bytes.push(end);
        let at = field.bytes.len() as u32;
        field.bytes.push(beaten);
        field.bytes.push(message);
        field.bytes.extend_from_slice(&word(0x1234));
        let mut state = State::new(&core, 42, 1234);
        let mut vm = Vm::start(&field, "EventScript_Return").unwrap();
        vm.pc = Some(at);
        vm.post_battle_pc = Some(target);
        assert!(matches!(vm.run(&field, &core, &mut state, 8), Ok(Step::End)), "the message after the command was never reached");
    }
}
