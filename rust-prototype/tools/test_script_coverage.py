"""Every script of the built story's maps (the first part, Pallet Town to Route 4 with Mt. Moon, 0.12.0's stretch: Cerulean City,
Routes 24 and 25 with Bill's house, and the stretch to the THUNDERBADGE: Route 5 and the Day Care, the Underground Path,
Route 6, Vermilion with its buildings, the S.S. ANNE, Route 11 and its gate, Diglett's Cave, and 0.15.0's Pokemon Tower, 1F to 7F) uses only commands, specials and
movement actions the game's script runner has: the next gap is a red test, not a player's dead end. What is not built waits on
NOT_YET by name, grouped by the piece that will build it; what the runner answers with a stand-in that is not FireRed's
behaviour waits on STUBS.

The walk starts from everything a map starts, as the game's own data names it (T-2): every object, sign and trigger (coord event)
of the map (the script label the event carries, whatever its prefix: a SHARED script such as EventScript_CutTree is walked), the
map's own script table (MAP_SCRIPT_ON_FRAME_TABLE and ON_WARP_INTO_MAP_TABLE read as their tables), and every
`<Map>_EventScript_*` label. It follows goto, call, the std scripts and a trainer battle's continuations. Each command's
arguments are sized by the decompilation's own macros (asm/macros/event.inc). The movement data an applymovement points at is
read to its end (step_end) and each action is checked against the action decoder of src/actors.rs. What the runner has is read
from its source: the commands matched in field.rs's runner, the specials it answers itself (field::VM_SPECIALS), and the
specials the field answers (field_screen.rs).

A gap listed in NOT_YET (or a stand-in listed in STUBS), with its reason, is known and allowed; any other fails, and so does a
listed one that is gone (the list stays true).

usage: python -I tools/test_script_coverage.py   (needs data/field.json and reference/pokefirered)
"""
import json
import os
import re
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
REF = ROOT / 'reference' / 'pokefirered'
FIRST_PART = re.compile(r'^(PalletTown|Route1|ViridianCity|Route22|Route2|ViridianForest|PewterCity|Route3|MtMoon|Route4|CeruleanCity|Route24|Route25)(_|$)')
# The stretch to the THUNDERBADGE (0.13.0, T-2): the decompilation's maps of Route 5 (with the Day Care and the south gate), the
# Underground Path, Route 6 (with its gate and the unused house), Vermilion (with the Centers' two floors, the Gym, the Fan Club),
# the S.S. ANNE, Route 11 (with its gate) and Diglett's Cave: 53.
STRETCH = re.compile(r'^(Route5|UndergroundPath|Route6|VermilionCity|SSAnne|Route11|DiglettsCave)(_|$)')
# The Pokemon Tower (0.15.0, R-6): the decompilation's seven floors, 1F to 7F (the ghosts, the purified zone, the MAROWAK battle, the
# three ROCKET grunts, MR. FUJI).
TOWER = re.compile(r'^PokemonTower(_|$)')
# Stretch 5 (0.17.0): Routes 12 to 18 with their gates and houses, Fuchsia City with its buildings, and the Safari Zone's maps (the
# Secret House and the rest houses too): 37 of the decompilation, less the Center's Cable Club floor.
SOUL = re.compile(r'^(Route12|Route13|Route14|Route15|Route16|Route17|Route18|FuchsiaCity|SafariZone)(_|$)')
# Stretch 6 (0.19.0): Saffron City with its buildings (the Gym, the Dojo, the Fan Club) and Silph Co.'s eleven floors with the lift: 24 of the
# decompilation, less the Center's Cable Club floor.
MARSH = re.compile(r'^(SaffronCity|SilphCo)(_|$)')
# Stretch 7 (0.19.0): Routes 19 to 21, the Seafoam Islands' five floors, Cinnabar Island with its Gym, Mart, Center and the Lab's four rooms,
# and the Pokemon Mansion's four floors: 23 of the decompilation, less the Center's Cable Club floor and Route 19's unused house.
VOLCANO = re.compile(r'^(Route19|Route20|Route21|SeafoamIslands|CinnabarIsland|PokemonMansion)(_|$)')
# Stretch 8 (0.21.0): Route 23, Victory Road's three floors, the Indigo Plateau (outside, the Center's two floors), the League's five rooms and
# the Hall of Fame: 14 of the decompilation, less Route 23's unused house.
LEAGUE = re.compile(r'^(Route23|VictoryRoad|IndigoPlateau|PokemonLeague)(_|$)')
# 0.24.0: Navel Rock (LUGIA at its base, HO-OH at its summit, the two long paths) and Birth Island (DEOXYS and its triangle): 24 maps, the
# decompilation's every one.
ISLES = re.compile(r'^(NavelRock|BirthIsland)(_|$)')
# 0.23.0, the Sevii story (SV-1 to SV-10): Celio's Center, Mt. Ember's exterior and the Ruby Path's eight maps, the Sapphire Room, Five Isle
# Meadow, the Rocket Warehouse, Selphy's Lost Cave room, Resort Gorgeous and her house, the Joyful Game Corner, the Berry Forest and Three
# Island's first house (Lostelle), Four Island with its Day Care, and the Water Labyrinth (the TOGEPI egg): 22 maps. The islands' other
# buildings, the Icefall Cave, the Trainer Tower and the other Sevii places are not part of the story and not walked yet.
SEVII = re.compile(r'^(OneIsland_PokemonCenter_1F|MtEmber_Exterior|MtEmber_RubyPath_\w+|SixIsland_DottedHole_SapphireRoom|FiveIsland_Meadow'
                   r'|FiveIsland_RocketWarehouse|FiveIsland_LostCave_Room10|FiveIsland_ResortGorgeous|FiveIsland_ResortGorgeous_House'
                   r'|TwoIsland_JoyfulGameCorner|ThreeIsland_BerryForest|ThreeIsland_House1|FourIsland|FourIsland_PokemonDayCare'
                   r'|FiveIsland_WaterLabyrinth)$')
# Maps of the patterns above that are NOT in the game (data/world.json has no map with that source): not walked. The test fails
# when a map is missing from the game and not named here, and when a map named here is in the game after all.
NOT_IN_THE_GAME = {
    'Route6_UnusedHouse': 'the unused house of Route 6 (FireRed never links a door to it)',
    'Route19_UnusedHouse': 'the unused house of Route 19 (FireRed never links a door to it)',
    'Route23_UnusedHouse': 'the unused house of Route 23 (FireRed never links a door to it)',
}
# Scripts the ENGINE starts with no map event (T-2): FireRed's C names them (field_control_avatar.c, field_specials.c, the
# metatile behaviors). Every label of these files of the decompilation's data/scripts, and the single labels below.
ENGINE_FILES = ('flavor_text.inc', 'field_moves.inc')
ENGINE_LABELS = ('EventScript_HiddenItemScript', 'EventScript_PC', 'EventScript_PokemartSign', 'EventScript_PokecenterSign',
                 'EventScript_UseSurf', 'EventScript_CurrentTooFast', 'EventScript_Waterfall', 'EventScript_CantUseWaterfall',
                 'EventScript_TrashBin', 'EventScript_WallTownMap', 'EventScript_ItemfinderDigUpUnderfootItem',
                 # BR-1 to BR-8: Four Island's Day Care (its maps are not in the game yet, the unit test runs these through the runner): the
                 # man outside, the woman inside, and the hatch script the step counter starts (field_control_avatar.c 664-675).
                 'FourIsland_EventScript_DaycareMan', 'FourIsland_PokemonDayCare_EventScript_DaycareWoman', 'EventScript_EggHatch')

# Known gaps, grouped by the piece that will build them; each name with the script that uses it and why it waits. Commands and
# specials by their FireRed names; a movement action as `movement:` and its name in asm/macros/movement.inc.
NOT_YET_GROUPS = {
    'move tutors': {
    },
    'Cable Club': {
        'messageautoscroll': "the Centers' Cable Club rooms (link play): VermilionCity_PokemonCenter_2F and the other Centers' 2F",
        'CloseLink': "the Centers' Cable Club rooms (link play)",
        'DoCableClubWarp': "the Centers' Cable Club rooms (link play)",
        'DoesPartyHaveEnigmaBerry': "the Centers' Cable Club rooms (link play)",
        'Field_AskSaveTheGame': "the Centers' Cable Club rooms (link play): saving before a link",
        'LoadPlayerBag': "the Centers' Cable Club rooms (link play)",
        'SavePlayerParty': "the Centers' Cable Club rooms (link play)",
        'SetCableClubWarp': "the Centers' Cable Club rooms (link play)",
        'TryBattleLinkup': "the Centers' Cable Club rooms (link play)",
        'TryTradeLinkup': "the Centers' Cable Club rooms (link play)",
        'ShowBerryCrushRankings': "Cerulean House 5's BERRY CRUSH rankings (link play)",
        'HasAtLeastOneBerry': "the Centers' DIRECT CORNER attendant (Common_EventScript_DirectCornerAttendant, link play)",
        'IsBadEggInParty': "the Centers' Union Room and Direct Corner attendants (link play)",
        'IsWirelessAdapterConnected': "the Centers' Union Room and Direct Corner attendants (link play)",
        'RunUnionRoom': 'Common_EventScript_UnionRoomAttendant (link play)',
        'Script_ResetUnionRoomTrade': 'Common_EventScript_UnionRoomAttendant (link play)',
        'TryBecomeLinkLeader': 'Common_EventScript_DirectCornerAttendant (link play)',
        'TryJoinLinkGroup': 'Common_EventScript_DirectCornerAttendant (link play)',
        'warpspinenter': 'Common_EventScript_UnionRoomAttendant (link play): the spin into the Union Room',
        'trywondercardscript': "CableClub_EventScript_MysteryGiftMan (the Centers' Mystery Gift)",
        'ShowEasyChatScreen': 'MysteryEventClub_EventScript_Woman (the Pewter Center: the Mystery Event Club, easy chat)',
        'ShowEasyChatMessage': 'MysteryEventClub_EventScript_Woman (easy chat)',
        'ChooseMonForWirelessMinigame': "TwoIsland_JoyfulGameCorner's wireless minigames (link play)",
        'IsDodrioInParty': "TwoIsland_JoyfulGameCorner's Dodrio Berry-Picking (link play)",
        'IsPokemonJumpSpeciesInParty': "TwoIsland_JoyfulGameCorner's Pokemon Jump (link play)",
        'ShowDodrioBerryPickingRecords': "TwoIsland_JoyfulGameCorner's records of Dodrio Berry-Picking (link play)",
        'ShowPokemonJumpRecords': "TwoIsland_JoyfulGameCorner's records of Pokemon Jump (link play)",
    },
    'Braille (the dot-letter signs)': {
        'braillemessage': "the Ruby Path's B4F and B5F and the Sapphire Room's braille signs: the dotted font and its window are not built",
        'getbraillestringwidth': "the Ruby Path's B5F and the Sapphire Room's braille signs (the window's width)",
        'BrailleCursorToggle': "the Ruby Path's B5F braille sign (the blinking cursor of the window)",
    },
    "Bill's teleporter": {
    },
    'the S.S. ANNE (0.13.0 R3)': {
    },
    'the PCs (the engine script EventScript_PC)': {
    },
    'the Move Deleter (0.17.0, being built)': {
    },
    'the Safari Zone (0.17.0, being built)': {
    },
    'the Cycling Road (0.17.0, being built)': {
    },
    'e-Reader (the Seven Island trainer house)': {
        'ValidateEReaderTrainer': "SevenIsland_House_Room1's e-Reader trainer (needs the e-Reader link)",
        'SetEReaderTrainerGfxId': "SevenIsland_House_Room1's e-Reader trainer (needs the e-Reader link)",
        'BufferEReaderTrainerName': "SevenIsland_House_Room1's e-Reader trainer (needs the e-Reader link)",
        'BufferEReaderTrainerGreeting': "SevenIsland_House_Room1's e-Reader trainer (needs the e-Reader link)",
        'StartSpecialBattle': "SevenIsland_House_Room1's e-Reader trainer battle (needs the e-Reader link)",
        'ChooseHalfPartyForBattle': "SevenIsland_House_Room1's e-Reader trainer battle (needs the e-Reader link)",
        'ReducePlayerPartyToThree': "SevenIsland_House_Room1's e-Reader trainer battle (needs the e-Reader link)",
    },
    'Seagallop (the Sevii ferry)': {
        'DoSeagallopFerryScene': 'a sailing to a place the game has no map for (Navel Rock, Birth Island): the Rainbow Pass lists them, the boat sails to Vermilion, Cinnabar and One to Seven Island',
    },
}
NOT_YET = {name: f'{group}: {why}' for group, names in NOT_YET_GROUPS.items() for name, why in names.items()}

# Names the runner HAS but answers with a stand-in that is not FireRed's behaviour (facts 2.2). Each is a stub while its test
# on the runner's source holds; the day a builder replaces it the test below fails until the name is taken off the list.
STUB_GROUPS = {
    'DIVE (the field moves)': {
        'dofieldeffect FLDEFF_USE_DIVE': 'no dive scene',
    },
    'the PCs in the field': {
        'HallOfFamePCBeginFade': 'the PC menu HALL OF FAME row with no team recorded (cannot happen once the game is cleared): one line, then LOG OFF; with records the screen opens',
        'ChangeBoxPokemonNickname': "the naming screen of a Pokemon sent to a box after a catch (the Centers' PC and pc_transfer.inc) does not open",
    },
}
STUBS = {name: f'{group}: {why}' for group, names in STUB_GROUPS.items() for name, why in names.items()}
# Names the runner has whose arm DOES NOTHING (empty, or only reads its operands, or answers a constant) and whose lack no player
# sees: FireRed's own effect is invisible, or belongs to something the game does not have. Each with its reason. Two-way, as the others.
NOOP_ON_PURPOSE = {
    # Navel Rock's summit and Birth Island
    'setweather': 'WEATHER: no field weather exists in the game (no rain, fog, shade or sandstorm is drawn on any map), so the summit of Navel Rock has HO-OH clear a shade that is not drawn; add the arm when field weather is built',
    'doweather': 'WEATHER: no field weather exists in the game (see setweather)',
    'SetDeoxysTrianglePalette': "the triangle's colours are read from VAR_DEOXYS_INTERACTION_NUM every frame by legend_look.rs (legend::PALETTE), so loading them has nothing left to do",
    # the quest log, the fame checker, the help system, link play, the VS SEEKER, Mystery Gift: not in this game
    'QuestLog_CutRecording': 'no quest log: FireRed records the player\'s inputs for a replay screen',
    'QuestLog_StartRecordingInputsAfterDeferredEvent': 'no quest log',
    'SetUsedPkmnCenterQuestLogEvent': 'no quest log',
    'GetQuestLogState': 'no quest log: 0, as FireRed answers while nothing plays back',
    'SetHelpContextForMap': 'no help system',
    'Script_SetHelpContext': 'no help system',
    'BackupHelpContext': 'no help system',
    'RestoreHelpContext': 'no help system',
    'HelpSystem_Disable': 'no help system',
    'HelpSystem_Enable': 'no help system',
    'InitUnionRoom': "the Union Room's wireless task: no link play",
    'BufferUnionRoomPlayerName': 'no link play: no other player',
    'ValidateSavedWonderCard': 'no Mystery Gift: no card saved',
    'WonderNews_GetRewardInfo': 'no Mystery Gift: no news reward',
    'SetUnlockedPokedexFlags': 'sets the GameCube link unlock flags (save_location.c): no GameCube link',
    'DrawWholeMapView': "redraws the map after a script changed it: the game's own map redraws when its tiles change",
    'DisableMsgBoxWalkaway': 'a message box here never lets the player walk away',
    'SetWalkingIntoSignVars': 'the sign a player walks into: the game starts a sign by facing it',
    # commands whose FireRed body is empty or whose effect the game draws itself
    'erasebox': "FireRed's own body is commented out (scrcmd.c 1494-1503)",
    'incrementgamestat': 'game statistics are not kept: nothing a player sees',
    'signmsg': 'the message box frame: the field draws one box for a sign and a person',
    'normalmsg': 'the message box frame: the field draws one box for a sign and a person',
    'waitdooranim': "the door's own opening (opendoor, closedoor) finishes in its step",
}


def block(text):
    """The first `{ ... }` of `text` with its braces balanced (an arm's body), or the text itself when it holds none."""
    if not text.startswith('{'):
        return text
    depth = 0
    for i, ch in enumerate(text):
        depth += (ch == '{') - (ch == '}')
        if depth == 0:
            return text[:i + 1]
    return text


def noop_names():
    """The commands and specials whose arm in the runner does nothing, read from the source: a command arm that is empty or
    only reads its operands (field.rs), a special arm that is an empty block or answers one constant (field_screen.rs, and the
    specials field.rs answers itself)."""
    out = {}
    field = re.sub(r'//[^\n]*', '', (ROOT / 'src/field.rs').read_text(encoding='utf-8'))
    body = field[field.index('        match name {'):field.index('Unported original command')]
    arms = list(re.finditer(r'\n            ((?:"\w+"\s*\|?\s*)+)=>', body))
    reads = r'(?:let\s+_\w*\s*=\s*self\.\w+\([^;]*\)\?;|for _ in 0\.\.\d+\s*\{\s*self\.\w+\(data\)\?;\s*\})'
    for i, m in enumerate(arms):
        end = arms[i + 1].start() if i + 1 < len(arms) else len(body)
        if re.fullmatch(r'\{\s*(?:' + reads + r'\s*)*\}\s*,?\s*', body[m.end():end].strip() + ' '):
            for n in re.findall(r'"(\w+)"', m.group(1)):
                out[n] = 'command'
    # The specials the runner's own table answers: a constant.
    for m in re.finditer(r'"(\w+)"\s*=>\s*\{\s*state\.events\.var_set\(\w+,\s*\d+\)\?;\s*return Ok\(None\);\s*\}', field):
        out[m.group(1)] = 'special'
    screen = re.sub(r'//[^\n]*', '', (ROOT / 'src/field_screen.rs').read_text(encoding='utf-8'))
    part = screen[screen.index('Host::Special { name, destination } => match name.as_str() {'):screen.index('Unported original special')]
    arms = list(re.finditer(r'\n\s+((?:"\w+"\s*\|?\s*)+)=>\s*', part))
    constant = r'\{\s*(?:let dest = destination\.unwrap_or\(0x800d\);\s*)?session\.state\.events\.var_set\((?:dest|0x[0-9a-fA-F]+),\s*\d+\)\?;\s*\}'
    for i, m in enumerate(arms):
        end = arms[i + 1].start() if i + 1 < len(arms) else len(part)
        b = block(part[m.end():end].strip())
        if re.fullmatch(r'\{\s*\}', b) or re.fullmatch(constant, b) \
                or re.fullmatch(r'\{\s*if replay\.scene \{ return Err\([^;]*\); \}\s*\}', b):
            for n in re.findall(r'"(\w+)"', m.group(1)):
                out[n] = 'special'
    return out


def stub_names():
    """The stand-ins that are still stand-ins, read from the runner's source: a dofieldeffect for any FLDEFF_ the field screen
    has no arm of its own for."""
    screen = (ROOT / 'src/field_screen.rs').read_text(encoding='utf-8')
    out = set()
    handled = set(re.findall(r'Host::DoFieldEffect\((FLDEFF_\w+)\)', screen))
    effects = re.findall(r'#define\s+(FLDEFF_\w+)\s+\d+', (REF / 'include/constants/field_effects.h').read_text(encoding='utf-8'))
    out |= {'dofieldeffect ' + e for e in effects if e not in handled}
    # A special whose arm says one plain line through `stand_in(` is a stand-in too: the player sees the lack.
    part = screen[screen.index('Host::Special { name, destination } => match name.as_str() {'):screen.index('Unported original special')]
    arms = list(re.finditer(r'\n\s+((?:"\w+"\s*\|?\s*)+)=>\s*', part))
    for i, m in enumerate(arms):
        end = arms[i + 1].start() if i + 1 < len(arms) else len(part)
        if 'stand_in(' in part[m.end():end]:
            out |= set(re.findall(r'"(\w+)"', m.group(1)))
    return out


def macro_sizes():
    """Opcode -> the sizes of its arguments, from each primitive macro (first line `.byte 0xNN`; a macro made of
    `.ifb` branches gives each branch's opcode). The helper macros inside: stringvar one byte, map two, formatwarp
    seven (map, warp id, x, y in every branch)."""
    sizes, macro = {}, None
    for line in (REF / 'asm/macros/event.inc').read_text(encoding='utf-8').splitlines():
        s = line.strip()
        m = re.match(r'\.macro\s+(\w+)', s)
        if m:
            macro = {'op': None, 'args': [], 'stop': False, 'branch': False}
            continue
        if macro is None:
            continue
        if s.startswith('.endm'):
            if macro['op'] is not None:
                sizes.setdefault(macro['op'], macro['args'])
            macro = None
            continue
        if macro['op'] is None and (s.startswith('.ifb') or s.startswith('.ifnb')):
            macro['branch'] = True
            continue
        if macro['branch'] and (s.startswith('.else') or s.startswith('.endif')):
            if macro['op'] is not None:
                sizes.setdefault(macro['op'], macro['args'])
            macro['op'], macro['args'], macro['stop'] = None, [], False
            continue
        if macro['stop']:
            continue
        if s.startswith('.if') or s.startswith('.elseif') or s.startswith('.else'):
            macro['stop'] = True
            continue
        if macro['op'] is not None:
            helper = re.match(r'(stringvar|map|formatwarp)\s', s)
            if helper:
                macro['args'].append({'stringvar': 1, 'map': 2, 'formatwarp': 7}[helper.group(1)])
                if helper.group(1) == 'formatwarp':
                    macro['stop'] = True
                continue
        m = re.match(r'\.(byte|2byte|4byte)\s+([^@]*)', s)
        if m:
            size = {'byte': 1, '2byte': 2, '4byte': 4}[m.group(1)]
            value = m.group(2).strip()
            if macro['op'] is None:
                if size == 1 and re.fullmatch(r'0x[0-9a-fA-F]+|\d+', value):
                    macro['op'] = int(value, 0)
                else:
                    macro['stop'] = True
            else:
                macro['args'].append(size)
        elif macro['op'] is None and s and not s.startswith('@'):
            macro['stop'] = True
    return sizes


def runner_names():
    """The commands field.rs's runner matches, the specials it answers itself, and the specials field_screen.rs answers."""
    def code_of(path):
        # Comments out, so a comment between two names of one arm does not hide a name.
        return re.sub(r'//[^\n]*', '', (ROOT / path).read_text(encoding='utf-8'))
    field = code_of('src/field.rs')
    body = field[field.index('        match name {'):field.index('Unported original command')]
    commands = set(re.findall(r'"(\w+)"\s*(?=\||=>)', body))
    vm = re.search(r'VM_SPECIALS: \[&str; \d+\] = \[([^\]]*)\]', field)
    specials = set(re.findall(r'"(\w+)"', vm.group(1)))
    screen = code_of('src/field_screen.rs')
    part = screen[screen.index('Host::Special { name, destination } => match name.as_str() {'):screen.index('Unported original special')]
    specials |= set(re.findall(r'"(\w+)"\s*(?=\||=>)', part))
    return commands, specials


def movement_names():
    """MOVEMENT_ACTION_* value -> its name in asm/macros/movement.inc (lower case: `cut_tree`)."""
    text = (REF / 'include/constants/event_object_movement.h').read_text(encoding='utf-8')
    return {int(v, 0): n.lower() for n, v in re.findall(r'#define\s+MOVEMENT_ACTION_(\w+)\s+(0x[0-9A-Fa-f]+|\d+)\b', text)}


def decoder_actions():
    """The movement actions src/actors.rs's decoder answers, from its match arms (the arms before `Unported original movement
    action`); 0xfe (step_end) ends the data before the match."""
    src = re.sub(r'//[^\n]*', '', (ROOT / 'src/actors.rs').read_text(encoding='utf-8'))
    body = src[src.index('let (dir, frames, walk) = match action {'):src.index('Unported original movement action')]
    out = {0xfe}
    # The emotes (0x62 exclamation mark, 0x63 question mark) are started before the match, by emote_starts.
    emote = re.search(r'fn emote_starts.*?matches!\(byte\(data, t\.pc\)\?,\s*((?:0x[0-9a-fA-F]+\s*\|?\s*)+)\)', src, re.S)
    out |= {int(x, 0) for x in re.findall(r'0x[0-9a-fA-F]+', emote.group(1))} if emote else set()
    for arm in re.findall(r'^\s+((?:0x[0-9a-fA-F]+(?:\s*\.\.=\s*0x[0-9a-fA-F]+)?\s*\|?\s*)+)=>', body, re.M):
        for part in arm.split('|'):
            part = part.strip()
            if not part:
                continue
            if '..=' in part:
                a, b = (int(x, 0) for x in part.split('..='))
                out |= set(range(a, b + 1))
            else:
                out.add(int(part, 0))
    return out


def game_events():
    """source map name -> the script labels the game's own imported data gives its objects, signs, triggers and hidden items
    (data/world.json, with data/actors.json's objects and triggers), and whether the map is in the game."""
    world = json.loads((ROOT / 'data/world.json').read_text(encoding='utf-8'))['maps']
    actors = json.loads((ROOT / 'data/actors.json').read_text(encoding='utf-8'))['maps']
    out = {}
    for m in world:
        scripts = {e.get('script') for group in ('npcs', 'signs', 'coords') for e in m.get(group, [])}
        scripts |= {e.get('script') for group in ('objects', 'coords') for e in actors.get(m['id'], {}).get(group, [])}
        out[m['source']] = {s for s in scripts if s and s not in ('0x0', 'NULL', '0')}
    return out


def engine_labels(labels):
    """The scripts the engine starts: every label of ENGINE_FILES and the ENGINE_LABELS, as (label, address)."""
    names = set(ENGINE_LABELS)
    for f in ENGINE_FILES:
        names |= set(re.findall(r'^(EventScript_\w+)::', (REF / 'data/scripts' / f).read_text(encoding='utf-8'), re.M))
    return sorted((n, labels[n]) for n in names if n in labels), sorted(n for n in names if n not in labels and n in ENGINE_LABELS)


def map_starts(maps, labels, code, u, events):
    """(map, script label, address) for every script a map starts: its script table's entries, the labels the game's own data
    gives its objects, signs and triggers (whatever the prefix), and every `<Map>_EventScript_*` label."""
    starts, missing = [], []
    for m in maps:
        table = labels.get(m + '_MapScripts')
        while table is not None and code[table] != 0:
            kind, target = code[table], u(table + 1, 4)
            if kind in (2, 4):  # MAP_SCRIPT_ON_FRAME_TABLE, ON_WARP_INTO_MAP_TABLE: (var, value, script) until var 0
                row = target
                while u(row, 2) != 0:
                    starts.append((m, m + '_MapScripts', u(row + 4, 4)))
                    row += 8
            else:
                starts.append((m, m + '_MapScripts', target))
            table += 5
        starts += [(m, name, address) for name, address in labels.items() if name.startswith(m + '_EventScript_')]
        for script in sorted(events[m]):
            if script in labels:
                starts.append((m, script, labels[script]))
            else:
                missing.append(f'{m}: script {script}')
    return starts, missing


def walk_scripts(starts, archive, seen=None):
    """Follow every start. Returns (gaps, seen): gaps maps a missing name (a command, a special, `movement:<action>`, or a
    `dofieldeffect FLDEFF_X`) to the set of the (map, label) starts it was first reached from."""
    code, labels, handlers, std = archive['bytes'], archive['labels'], archive['handlers'], archive['std']
    specials_table = re.findall(r'^\s*def_special\s+(\w+)', (REF / 'data/specials.inc').read_text(encoding='utf-8'), re.M)
    sizes = macro_sizes()
    commands, specials = runner_names()
    actions, action_names = decoder_actions(), movement_names()
    effects = {int(v): n for n, v in re.findall(r'#define\s+(FLDEFF_\w+)\s+(\d+)', (REF / 'include/constants/field_effects.h').read_text(encoding='utf-8'))}

    def u(at, n):
        return int.from_bytes(bytes(code[at:at + n]), 'little')

    gaps, seen = {}, set() if seen is None else seen
    reached = {}
    for map_name, label, start in starts:
        origin = (map_name, label)
        todo = [start]
        while todo:
            pc = todo.pop()
            while pc is not None and pc not in seen and pc < len(code):
                seen.add(pc)
                op = code[pc]
                name = handlers[op].replace('ScrCmd_', '')
                reached.setdefault(name, set()).add(origin)
                at = pc + 1
                if name == 'trainerbattle':
                    kind = code[at]
                    count = {0: 2, 1: 3, 2: 3, 3: 1, 4: 3, 5: 2, 6: 4, 7: 3, 8: 4, 9: 2}[kind]
                    at += 5
                    pointers = [u(at + 4 * i, 4) for i in range(count)]
                    if kind in (1, 2):
                        todo.append(pointers[2])
                    if kind in (6, 8):
                        todo.append(pointers[3])
                    if name not in commands:
                        gaps.setdefault(name, set()).add(origin)
                    pc = at + 4 * count
                    continue
                if op not in sizes:
                    raise AssertionError(f'{origin}: command {name} has no size in the macros')
                if name not in commands:
                    gaps.setdefault(name, set()).add(origin)
                values = []
                for size in sizes[op]:
                    values.append(u(at, size))
                    at += size
                if name in ('goto', 'call'):
                    todo.append(values[0])
                elif name in ('goto_if', 'call_if'):
                    todo.append(values[1])
                elif name in ('gotostd', 'callstd', 'gotostd_if', 'callstd_if'):
                    todo.append(std[values[-1]])
                elif name in ('special', 'specialvar'):
                    special = specials_table[values[-1]]
                    reached.setdefault(special, set()).add(origin)
                    if special not in specials:
                        gaps.setdefault(special, set()).add(origin)
                elif name == 'dofieldeffect':
                    gaps.setdefault('@use dofieldeffect ' + effects.get(values[0], str(values[0])), set()).add(origin)
                elif name in ('applymovement', 'applymovementat'):
                    row = values[1]      # localId, the movement data, then (applymovementat) a map
                    for _ in range(300):
                        action = code[row]
                        row += 1
                        if action not in actions:
                            gaps.setdefault('movement:' + action_names.get(action, hex(action)), set()).add(origin)
                        if action == 0xfe:
                            break
                if name in ('end', 'return', 'goto', 'gotostd'):
                    break
                pc = at
    gaps['@reached'] = reached
    return gaps, seen


def coverage(pattern_list=(FIRST_PART, STRETCH, TOWER, SOUL, MARSH, VOLCANO, LEAGUE, ISLES, SEVII)):
    """The walk over the covered maps and the engine's scripts. Returns a dict: maps (walked), absent (decomp maps of the
    patterns that are not in the game), starts, gaps (commands, specials, movement), uses (stand-ins reached: dofieldeffect),
    reached (every command and special reached), seen, labels, missing (events naming a label the archive lacks), engine
    (the engine's labels not in the archive)."""
    archive = json.loads((ROOT / 'data/field.json').read_text(encoding='utf-8'))
    code, labels = archive['bytes'], archive['labels']

    def u(at, n):
        return int.from_bytes(bytes(code[at:at + n]), 'little')

    events = game_events()
    decomp = sorted(d.name for d in (REF / 'data/maps').iterdir() if d.is_dir() and any(p.match(d.name) for p in pattern_list))
    maps = [m for m in decomp if m in events]
    absent = [m for m in decomp if m not in events]
    starts, missing = map_starts(maps, labels, code, u, events)
    extra, engine_missing = engine_labels(labels)
    starts += [('(the engine)', name, address) for name, address in extra]
    gaps, seen = walk_scripts(starts, archive)
    reached = gaps.pop('@reached')
    uses = {k[len('@use '):]: v for k, v in gaps.items() if k.startswith('@use ')}
    gaps = {k: v for k, v in gaps.items() if not k.startswith('@use ')}
    return dict(maps=maps, absent=absent, starts=starts, gaps=gaps, uses=uses, reached=reached, seen=seen, labels=labels,
                missing=missing, engine_missing=engine_missing)


def first_part_gaps():
    """The old entry point: the walk over the first part and 0.12.0's stretch only (kept for the maps already shipped)."""
    c = coverage((FIRST_PART,))
    return c['maps'], len(c['starts']), c['gaps']


class Coverage(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if not (ROOT / 'data/field.json').exists() or not (ROOT / 'data/world.json').exists() or not REF.exists():
            # Where CI is set the data and the decomposition must be there: a skipped check is a check nobody runs.
            if os.environ.get('CI'):
                raise AssertionError('CI: data/field.json, data/world.json or reference/pokefirered is missing, so the script coverage cannot be checked')
            raise unittest.SkipTest('needs data/field.json, data/world.json and reference/pokefirered')
        c = coverage()
        cls.c, cls.maps, cls.gaps, cls.uses, cls.seen, cls.labels, cls.reached = c, c['maps'], c['gaps'], c['uses'], c['seen'], c['labels'], c['reached']

    def test_every_script_of_the_covered_maps_runs_on_the_runner(self):
        first = [m for m in self.maps if FIRST_PART.match(m)]
        stretch = [m for m in self.maps if STRETCH.match(m)]
        tower = [m for m in self.maps if TOWER.match(m)]
        soul = [m for m in self.maps if SOUL.match(m)]
        marsh = [m for m in self.maps if MARSH.match(m)]
        volcano = [m for m in self.maps if VOLCANO.match(m)]
        league = [m for m in self.maps if LEAGUE.match(m)]
        isles = [m for m in self.maps if ISLES.match(m)]
        sevii = [m for m in self.maps if SEVII.match(m)]
        self.assertEqual(len(first), 51, "the built story's maps in the game: the first part's 37 and 0.12.0's stretch's 13 (Cerulean City, Routes 24 and 25)")
        self.assertEqual(len(stretch), 52, "the stretch to the THUNDERBADGE in the game: 53 of the decompilation, less two named in NOT_IN_THE_GAME")
        self.assertEqual(len(tower), 7, "the Pokemon Tower's floors in the game: 1F to 7F, all of the decompilation's")
        self.assertEqual(len(soul), 37, "stretch 5 in the game: 37 of the decompilation, less the Center's Cable Club floor named in NOT_IN_THE_GAME")
        self.assertEqual(len(marsh), 24, "stretch 6 in the game: 24 of the decompilation, less the Center's Cable Club floor named in NOT_IN_THE_GAME")
        self.assertEqual(len(volcano), 22, "stretch 7 in the game: 23 of the decompilation, less the Center's Cable Club floor and Route 19's unused house named in NOT_IN_THE_GAME")
        self.assertEqual(len(league), 13, "stretch 8 in the game: 14 of the decompilation, less Route 23's unused house named in NOT_IN_THE_GAME")
        self.assertEqual(len(isles), 24, "Navel Rock's 22 maps and Birth Island's two, all of the decompilation's")
        self.assertEqual(len(sevii), 22, "the Sevii story's maps in the game: Celio's Center, Mt. Ember's exterior and the Ruby Path (8), the Sapphire Room, Five Isle Meadow, the Warehouse, the Lost Cave room, Resort Gorgeous (2), the Game Corner, the Berry Forest, Three Island's house, Four Island (2), the Water Labyrinth")
        self.assertEqual(sorted(self.c['absent']), sorted(NOT_IN_THE_GAME), 'a covered map that is not in the game is named in NOT_IN_THE_GAME, and none named there is in the game')
        self.assertGreater(len(self.c['starts']), 1400, 'their scripts: the table entries, objects, signs, triggers, labels and the engine\'s')
        self.assertEqual(self.c['missing'], [], 'an event names a script label the archive does not have')
        self.assertEqual(self.c['engine_missing'], [], "a script the engine starts is not in the archive: import it")
        new = {k: sorted(v)[:3] for k, v in self.gaps.items() if k not in NOT_YET}
        self.assertEqual(new, {}, 'commands, specials or movement actions the runner lacks (port them, or list them in NOT_YET with the script that uses them)')
        # Review row 9 (2026-12-04): everything reachable but not built answers with the closed-for-now line (src/own_words.rs
        # CLOSED_FOR_NOW), but the pieces other open work builds now.
        words = (ROOT / 'src/own_words.rs').read_text(encoding='utf-8')
        listed = set(re.findall(r'"(\w+)",', words[words.index('pub const CLOSED_FOR_NOW:'):words.index('pub fn closed_line')]))
        being_built = ('berry powder', 'the Fan Club')
        open_gap = sorted(k for k, why in NOT_YET.items() if k in self.gaps and not why.startswith(being_built) and k not in listed)
        self.assertEqual(open_gap, [], 'in NOT_YET and reachable, but no closed-for-now line answers it: add it to CLOSED_FOR_NOW in src/own_words.rs')
        gone = sorted(k for k in NOT_YET if k not in self.gaps)
        self.assertEqual(gone, [], 'listed in NOT_YET but no longer missing: take them off the list')

    def test_every_label_of_every_map_script_file_is_in_the_data(self):
        # R-0: the assembler silently dropped every label starting with a capital L (Lavender Town's 94, three Saffron Fan Club
        # movements named LilycoveCity_...), so no script of a whole map was in data/field.json and nothing said so. Every label
        # a map's scripts.inc defines must be in the archive; a map with none of its labels there is named first.
        absent, whole = [], []
        for path in sorted((REF / 'data/maps').glob('*/scripts.inc')):
            names = set(re.findall(r'^(\w+)::?', path.read_text(encoding='utf-8'), re.M))
            lost = sorted(n for n in names if n not in self.labels)
            if names and len(lost) == len(names):
                whole.append(path.parent.name)
            absent += lost
        self.assertEqual(whole, [], 'maps none of whose script labels are in data/field.json')
        self.assertEqual(absent, [], 'script labels of a map the archive lacks')

    def test_a_shared_script_an_object_starts_is_walked_whatever_its_label(self):
        # EventScript_CutTree has no map prefix: the trees of Cerulean (26,32) and Vermilion (19,24) start it. Its four commands
        # and its movement 0x69 (cut_tree) are the runner's now (0.12.0 CUT): none is a gap any more.
        self.assertIn(self.labels['EventScript_CutTree'], self.seen)
        for name in ('checkpartymove', 'setfieldeffectargument', 'buffermovename', 'bufferpartymonnick', 'movement:cut_tree'):
            self.assertNotIn(name, self.gaps, name)
        # The engine's own scripts are walked too: the hidden item, the PC, the signs, the field moves.
        for label in ('EventScript_HiddenItemScript', 'EventScript_PC', 'EventScript_PokemartSign', 'EventScript_UseSurf'):
            self.assertIn(self.labels[label], self.seen, label)

    def test_what_the_runner_answers_with_nothing_is_listed_and_the_list_stays_true(self):
        noops = noop_names()
        stubs = stub_names()
        reached = set(self.reached) | set(self.uses)
        listed = set(STUBS) | set(NOOP_ON_PURPOSE)
        self.assertEqual(sorted(set(STUBS) & set(NOOP_ON_PURPOSE)), [], 'a name is a stub (a player sees the lack) or a no-op on purpose, not both')
        used = {k for k in reached if k in noops or k in stubs}
        self.assertEqual(sorted(used - listed), [], 'a name the covered scripts reach whose arm does nothing: list it in STUBS (a player sees the lack) or NOOP_ON_PURPOSE (with why)')
        self.assertEqual(sorted(k for k in listed if k not in noops and k not in stubs), [], 'listed, but the runner now does it for real: take it off the list')
        self.assertEqual(sorted(k for k in listed if k not in reached), [], 'listed, but no covered script reaches it')


if __name__ == '__main__':
    sys.exit(0 if unittest.main(exit=False, verbosity=2).result.wasSuccessful() else 1)
