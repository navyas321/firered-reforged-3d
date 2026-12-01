"""Every script of the built story's maps (the first part, Pallet Town to Route 4 with Mt. Moon, 0.12.0's stretch: Cerulean City,
Routes 24 and 25 with Bill's house, and the stretch to the THUNDERBADGE: Route 5 and the Day Care, the Underground Path,
Route 6, Vermilion with its buildings, the S.S. ANNE, Route 11 and its gate, Diglett's Cave) uses only commands, specials and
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

# Known gaps, grouped by the piece that will build them; each name with the script that uses it and why it waits. Commands and
# specials by their FireRed names; a movement action as `movement:` and its name in asm/macros/movement.inc.
NOT_YET_GROUPS = {
    'move tutors': {
        'ChooseMonForMoveTutor': 'the move tutors (PEWTER Museum, Route 4): the team chooser for a tutor',
    },
    'trades': {
        'GetTradeSpecies': "the in-game trades (Route 2's REYLEY, Cerulean House 3's; the stretch's UndergroundPath_NorthEntrance_EventScript_Saige, Route11_EastEntrance_2F_EventScript_Turner, VermilionCity_House2_EventScript_Elyssa)",
        'GetInGameTradeSpeciesInfo': 'the in-game trades (same scripts)',
        'CreateInGameTradePokemon': 'the in-game trades (same scripts)',
        'DoInGameTradeScene': 'the in-game trades (same scripts)',
    },
    'Cable Club': {
        'messageautoscroll': "the Centers' Cable Club rooms (link play): VermilionCity_PokemonCenter_2F and the other Centers' 2F",
        'setwarp': "the Centers' Cable Club rooms (link play)",
        'CloseLink': "the Centers' Cable Club rooms (link play)",
        'DoCableClubWarp': "the Centers' Cable Club rooms (link play)",
        'DoesPartyHaveEnigmaBerry': "the Centers' Cable Club rooms (link play)",
        'Field_AskSaveTheGame': "the Centers' Cable Club rooms (link play): saving before a link",
        'HasEnoughMonsForDoubleBattle': "the Centers' Cable Club rooms (link play)",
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
    },
    "Bill's teleporter": {
        'AnimateTeleporterCable': "Bill's teleporter scene (Route 25's SEA COTTAGE, after the CASCADEBADGE)",
        'AnimateTeleporterHousing': "Bill's teleporter scene (Route 25's SEA COTTAGE, after the CASCADEBADGE)",
        'SpawnCameraObject': "Bill's teleporter scene (Route 25's SEA COTTAGE): the camera object",
        'RemoveCameraObject': "Bill's teleporter scene (Route 25's SEA COTTAGE): the camera object",
    },
    'berry powder': {
        'DisplayBerryPowderVendorMenu': "Cerulean's berry powder vendor (House 5)",
        'PrintPlayerBerryPowderAmount': "Cerulean's berry powder vendor (House 5)",
        'RemoveBerryPowderVendorMenu': "Cerulean's berry powder vendor (House 5)",
        'Script_HasEnoughBerryPowder': "Cerulean's berry powder vendor (House 5)",
        'Script_TakeBerryPowder': "Cerulean's berry powder vendor (House 5)",
    },
    'CUT (0.13.0 R2)': {
        'checkpartymove': 'EventScript_CutTree (data/scripts/field_moves.inc), the tree objects of Cerulean (26,32) and Vermilion (19,24): the first party Pokemon that knows the move',
        'setfieldeffectargument': 'EventScript_CutTree: gFieldEffectArguments[n] for the field effect',
        'buffermovename': 'EventScript_CutTree: the move name into a string var',
        'bufferpartymonnick': 'EventScript_CutTree; also Route5_PokemonDayCare_EventScript_CheckOnMon / RetrieveMon (so it also waits on the Day Care)',
        'movement:cut_tree': 'Movement_CutTreeDown (field_moves.inc), run by EventScript_CutTreeDown: MOVEMENT_ACTION_CUT_TREE 0x69',
    },
    'the S.S. ANNE (0.13.0 R3)': {
        'getplayerxy': 'SSAnne_Exterior_ExitSSAnne: the player cell into two vars',
        'DoSSAnneDepartureCutscene': 'SSAnne_Exterior_ExitSSAnne: the horn, the ship sliding out with smoke and wake',
    },
    'the Day Care (0.13.0)': {
        'GetNumLevelsGainedForRoute5DaycareMon': 'Route5_PokemonDayCare_EventScript_CheckOnMon (data/scripts/day_care.inc)',
        'GetCostToWithdrawRoute5DaycareMon': 'Route5_PokemonDayCare_EventScript_CheckOnMon',
        'IsEnoughForCostInVar0x8005': 'Route5_PokemonDayCare_EventScript_CheckOnMon (RetrieveMon)',
        'SubtractMoneyFromVar0x8005': 'Route5_PokemonDayCare_EventScript_RetrieveMon',
        'TakePokemonFromRoute5Daycare': 'Route5_PokemonDayCare_EventScript_RetrieveMon',
        'IsThereMonInRoute5Daycare': 'Route5_PokemonDayCare_EventScript_DaycareMan',
        'CountPartyNonEggMons': "Route5_PokemonDayCare_EventScript_DaycareMan (TryGiveMon); also Common_EventScript_UnionRoomAttendant of the Centers' 2F (so it also waits on the Cable Club)",
        'ChooseSendDaycareMon': 'Route5_PokemonDayCare_EventScript_DaycareMan (TryGiveMon): the party chooser',
        'CountPartyAliveNonEggMons_IgnoreVar0x8004Slot': 'Route5_PokemonDayCare_EventScript_DaycareMan (TryGiveMon)',
        'GetSelectedMonNicknameAndSpecies': 'Route5_PokemonDayCare_EventScript_DaycareMan (TryGiveMon)',
        'PutMonInRoute5Daycare': 'Route5_PokemonDayCare_EventScript_DaycareMan (TryGiveMon)',
    },
    'Seagallop (the Sevii ferry)': {
        'IsPlayerLeftOfVermilionSailor': 'VermilionCity_EventScript_CheckSeagallopPresent (only once VAR_MAP_SCENE_VERMILION_CITY is 3 and the Sevii Islands are reached)',
        'GetSeagallopNumber': 'VermilionCity_EventScript_CheckSeagallopPresent',
        'DoSeagallopFerryScene': 'the Seagallop scripts of Vermilion',
        'DrawSeagallopDestinationMenu': 'the Seagallop destination menu',
        'GetSelectedSeagallopDestination': 'the Seagallop destination menu',
    },
}
NOT_YET = {name: f'{group}: {why}' for group, names in NOT_YET_GROUPS.items() for name, why in names.items()}

# Names the runner HAS but answers with a stand-in that is not FireRed's behaviour (facts 2.2). Each is a stub while its test
# on the runner's source holds; the day a builder replaces it the test below fails until the name is taken off the list.
STUB_GROUPS = {
    'trades (with the party chooser)': {
        'ChoosePartyMon': 'field_screen.rs sets VAR_0x8004 = 6 ("nothing chosen"): every script that asks (the trades, Daisy) answers declined',
    },
    'CUT (0.13.0 R2)': {
        'dofieldeffect FLDEFF_USE_CUT_ON_TREE': 'field.rs reads and leaves every field effect but the Center heal: no cut scene',
    },
}
STUBS = {name: f'{group}: {why}' for group, names in STUB_GROUPS.items() for name, why in names.items()}


def stub_names():
    """The stand-ins that are still stand-ins, read from the runner's source: ChoosePartyMon while its arm only writes the
    "nothing chosen" answer; a dofieldeffect for any FLDEFF_ the field screen has no arm of its own for."""
    screen = (ROOT / 'src/field_screen.rs').read_text(encoding='utf-8')
    out = set()
    if re.search(r'"ChoosePartyMon"\s*=>\s*\{\s*(//[^\n]*\s*)*session\.state\.events\.var_set\(0x8004,\s*6\)\?;\s*\}', screen):
        out.add('ChoosePartyMon')
    handled = set(re.findall(r'Host::DoFieldEffect\((FLDEFF_\w+)\)', screen))
    effects = re.findall(r'#define\s+(FLDEFF_\w+)\s+\d+', (REF / 'include/constants/field_effects.h').read_text(encoding='utf-8'))
    out |= {'dofieldeffect ' + e for e in effects if e not in handled}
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


def map_starts(maps, labels, code, u):
    """(map, script label or address) for every script a map starts: its script table's entries, its objects, signs and triggers
    (the decompilation's map.json, whatever prefix the label has), and every `<Map>_EventScript_*` label."""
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
        events = json.loads((REF / 'data/maps' / m / 'map.json').read_text(encoding='utf-8'))
        for group in ('object_events', 'bg_events', 'coord_events'):
            for event in events.get(group, []):
                script = event.get('script')
                if not script or script in ('0x0', 'NULL', '0'):
                    continue
                if script in labels:
                    starts.append((m, script, labels[script]))
                else:
                    missing.append(f'{m}: {group} script {script}')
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
    for map_name, label, start in starts:
        origin = (map_name, label)
        todo = [start]
        while todo:
            pc = todo.pop()
            while pc is not None and pc not in seen and pc < len(code):
                seen.add(pc)
                op = code[pc]
                name = handlers[op].replace('ScrCmd_', '')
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
                    if special not in specials:
                        gaps.setdefault(special, set()).add(origin)
                    if special == 'ChoosePartyMon':
                        gaps.setdefault('@use ChoosePartyMon', set()).add(origin)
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
    return gaps, seen


def coverage(pattern_list=(FIRST_PART, STRETCH)):
    """The walk over the covered maps: (maps, number of starts, gaps (commands, specials, movement), uses (the stand-ins
    reached), seen, label addresses, start problems)."""
    archive = json.loads((ROOT / 'data/field.json').read_text(encoding='utf-8'))
    code, labels = archive['bytes'], archive['labels']

    def u(at, n):
        return int.from_bytes(bytes(code[at:at + n]), 'little')

    maps = sorted(d.name for d in (REF / 'data/maps').iterdir() if d.is_dir() and any(p.match(d.name) for p in pattern_list))
    starts, missing = map_starts(maps, labels, code, u)
    gaps, seen = walk_scripts(starts, archive)
    uses = {k[len('@use '):]: v for k, v in gaps.items() if k.startswith('@use ')}
    gaps = {k: v for k, v in gaps.items() if not k.startswith('@use ')}
    return maps, starts, gaps, uses, seen, labels, missing


def first_part_gaps():
    """The old entry point: the walk over the first part and 0.12.0's stretch only (kept for the maps already shipped)."""
    maps, starts, gaps, _uses, _seen, _labels, _missing = coverage((FIRST_PART,))
    return maps, len(starts), gaps


class Coverage(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if not (ROOT / 'data/field.json').exists() or not REF.exists():
            raise unittest.SkipTest('needs data/field.json and reference/pokefirered')
        cls.maps, cls.starts, cls.gaps, cls.uses, cls.seen, cls.labels, cls.missing = coverage()

    def test_every_script_of_the_covered_maps_runs_on_the_runner(self):
        first = [m for m in self.maps if FIRST_PART.match(m)]
        stretch = [m for m in self.maps if STRETCH.match(m)]
        self.assertEqual(len(first), 51, "the built story's maps: the first part's 37 and 0.12.0's stretch's 14 (Cerulean City, Routes 24 and 25)")
        self.assertEqual(len(stretch), 53, "the stretch to the THUNDERBADGE: the decompilation's maps of Route 5, the Underground Path, Route 6, Vermilion, the S.S. ANNE, Route 11, Diglett's Cave")
        self.assertGreater(len(self.starts), 1500, 'their scripts: the table entries, objects, signs, triggers and labels')
        self.assertEqual(self.missing, [], 'an event names a script label the archive does not have')
        new = {k: sorted(v)[:3] for k, v in self.gaps.items() if k not in NOT_YET}
        self.assertEqual(new, {}, 'commands, specials or movement actions the runner lacks (port them, or list them in NOT_YET with the script that uses them)')
        gone = sorted(k for k in NOT_YET if k not in self.gaps)
        self.assertEqual(gone, [], 'listed in NOT_YET but no longer missing: take them off the list')

    def test_a_shared_script_an_object_starts_is_walked_whatever_its_label(self):
        # EventScript_CutTree has no map prefix: the trees of Cerulean (26,32) and Vermilion (19,24) start it. It uses four
        # commands the runner lacks, and its movement 0x69 (cut_tree) is not in the action decoder.
        self.assertIn(self.labels['EventScript_CutTree'], self.seen)
        for name in ('checkpartymove', 'setfieldeffectargument', 'buffermovename', 'bufferpartymonnick', 'movement:cut_tree'):
            self.assertIn(name, self.gaps, name)
        reached_from = {m for m, _label in self.gaps['checkpartymove']}
        self.assertTrue(reached_from & {'CeruleanCity', 'VermilionCity'}, reached_from)

    def test_stand_ins_the_runner_answers_are_listed_and_the_list_stays_true(self):
        stubs = stub_names()
        used = {k for k in self.uses if k in stubs}
        self.assertEqual(sorted(k for k in used if k not in STUBS), [], 'a stand-in the covered scripts use that is not listed in STUBS')
        self.assertEqual(sorted(k for k in STUBS if k not in stubs), [], 'listed in STUBS but the runner now does it for real: take it off')
        self.assertEqual(sorted(k for k in STUBS if k not in self.uses), [], 'listed in STUBS but no covered script uses it')


if __name__ == '__main__':
    sys.exit(0 if unittest.main(exit=False, verbosity=2).result.wasSuccessful() else 1)
