"""Every script of the built story's maps (the first part, Pallet Town to Route 4 with Mt. Moon, and 0.12.0's stretch:
Cerulean City, Routes 24 and 25 with Bill's house) uses only commands and specials the game's script runner has: the next
gap is a red test, not a player's dead end. What is beyond the CASCADEBADGE and not built waits on NOT_YET by name.

Each map's scripts are walked from the script archive (data/field.json, made by tools/import_field.py) the way the
runner reads them: from the map's own script table (MAP_SCRIPT_ON_FRAME_TABLE and ON_WARP_INTO_MAP_TABLE read as their
tables) and from every label of the map's event scripts, following goto, call and the std scripts. Each command's
arguments are sized by the decompilation's own macros (asm/macros/event.inc). What the runner has is read from its
source: the commands matched in field.rs's runner, the specials it answers itself (field::VM_SPECIALS), and the specials
the field answers (field_screen.rs).

A gap listed in NOT_YET, with its reason, is known and allowed; any other fails, and so does a listed gap that is gone
(the list stays true).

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

# Known gaps of the first part, each with why it waits. Commands and specials by their FireRed names.
NOT_YET = {
    'ChooseMonForMoveTutor': 'the move tutors (PEWTER Museum, Route 4): the team chooser for a tutor',
    'GetTradeSpecies': "the in-game trades (Route 2's REYLEY, Cerulean House 3's)",
    'GetInGameTradeSpeciesInfo': "the in-game trades (Route 2's REYLEY, Cerulean House 3's)",
    'CreateInGameTradePokemon': "the in-game trades (Route 2's REYLEY, Cerulean House 3's)",
    'DoInGameTradeScene': "the in-game trades (Route 2's REYLEY, Cerulean House 3's)",
    'messageautoscroll': "the Centers' Cable Club rooms (link play)",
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
    # 0.12.0's stretch (G-3): what is beyond the CASCADEBADGE or off the way to it, and not built.
    'AnimateTeleporterCable': "Bill's teleporter scene (Route 25's SEA COTTAGE, after the CASCADEBADGE)",
    'AnimateTeleporterHousing': "Bill's teleporter scene (Route 25's SEA COTTAGE, after the CASCADEBADGE)",
    'SpawnCameraObject': "Bill's teleporter scene (Route 25's SEA COTTAGE): the camera object",
    'RemoveCameraObject': "Bill's teleporter scene (Route 25's SEA COTTAGE): the camera object",
    'DisplayBerryPowderVendorMenu': "Cerulean's berry powder vendor (House 5)",
    'PrintPlayerBerryPowderAmount': "Cerulean's berry powder vendor (House 5)",
    'RemoveBerryPowderVendorMenu': "Cerulean's berry powder vendor (House 5)",
    'Script_HasEnoughBerryPowder': "Cerulean's berry powder vendor (House 5)",
    'Script_TakeBerryPowder': "Cerulean's berry powder vendor (House 5)",
    'ShowBerryCrushRankings': "Cerulean House 5's BERRY CRUSH rankings (link play)",
    'ListMenu': "the list menu: Cerulean House 1's badge guide and House 5's vendor",
    'ReturnToListMenu': "the list menu: Cerulean House 1's badge guide",
    'WonderNews_GetRewardInfo': "Cerulean House 4's WONDER NEWS berry man (Mystery Gift)",
}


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


def first_part_gaps():
    archive = json.loads((ROOT / 'data/field.json').read_text(encoding='utf-8'))
    code, labels, handlers, std = archive['bytes'], archive['labels'], archive['handlers'], archive['std']
    specials_table = re.findall(r'^\s*def_special\s+(\w+)', (REF / 'data/specials.inc').read_text(encoding='utf-8'), re.M)
    sizes = macro_sizes()
    commands, specials = runner_names()

    def u(at, n):
        return int.from_bytes(bytes(code[at:at + n]), 'little')

    maps = sorted(d.name for d in (REF / 'data/maps').iterdir() if d.is_dir() and FIRST_PART.match(d.name))
    starts = []
    for m in maps:
        table = labels.get(m + '_MapScripts')
        while table is not None and code[table] != 0:
            kind, target = code[table], u(table + 1, 4)
            if kind in (2, 4):  # MAP_SCRIPT_ON_FRAME_TABLE, ON_WARP_INTO_MAP_TABLE: (var, value, script) until var 0
                row = target
                while u(row, 2) != 0:
                    starts.append((m + '_MapScripts', u(row + 4, 4)))
                    row += 8
            else:
                starts.append((m + '_MapScripts', target))
            table += 5
        starts += [(name, address) for name, address in labels.items() if name.startswith(m + '_EventScript_')]
    gaps, seen = {}, set()
    for origin, start in starts:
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
                if name in ('end', 'return', 'goto', 'gotostd'):
                    break
                pc = at
    return maps, len(starts), gaps


class FirstPartCoverage(unittest.TestCase):
    def test_every_first_part_script_runs_on_the_runner(self):
        if not (ROOT / 'data/field.json').exists() or not REF.exists():
            self.skipTest('needs data/field.json and reference/pokefirered')
        maps, starts, gaps = first_part_gaps()
        self.assertEqual(len(maps), 51, "the built story's maps: the first part's 37 and 0.12.0's stretch's 14 (Cerulean City, Routes 24 and 25)")
        self.assertGreater(starts, 400, 'their scripts')
        new = {k: sorted(v)[:3] for k, v in gaps.items() if k not in NOT_YET}
        self.assertEqual(new, {}, 'commands or specials the runner lacks (port them, or list them in NOT_YET with why)')
        gone = sorted(k for k in NOT_YET if k not in gaps)
        self.assertEqual(gone, [], 'listed in NOT_YET but no longer missing: take them off the list')


if __name__ == '__main__':
    sys.exit(0 if unittest.main(exit=False, verbosity=2).result.wasSuccessful() else 1)
