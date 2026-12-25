"""The world import keeps every object FireRed places (BL-3017, design WORLD-story-objects-in-the-import.md, tests 1-4),
counted here straight from the pinned map.json and scripts.inc files, not from the importer's own report.
Run from rust-prototype after the importers: python -I tools/test_world_objects.py"""
import json
import os
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), 'letsgo'))
import game_data  # noqa: E402
MAPS = ROOT / 'reference/pokefirered/data/maps'
if not (ROOT / 'reference' / 'pokefirered').is_dir():
    WHY = 'no FireRed reference folder (reference/pokefirered) in this tree'
    if __name__ == '__main__':
        print('SKIP ' + WHY)
        raise SystemExit(0)
    import pytest
    pytest.skip(WHY, allow_module_level=True)
world = json.loads(pathlib.Path(game_data.data_file('world.json', ROOT)).read_text(encoding='utf-8'))
actors = json.loads(pathlib.Path(game_data.data_file('actors.json', ROOT)).read_text(encoding='utf-8'))
core = json.loads(pathlib.Path(game_data.data_file('core.json', ROOT)).read_text(encoding='utf-8'))
report = json.loads(pathlib.Path(game_data.data_file('world-report.json', ROOT)).read_text(encoding='utf-8'))
original = {m['id']: json.loads((MAPS / m['source'] / 'map.json').read_text(encoding='utf-8')) for m in world['maps']}
by_const = {json.loads(p.read_text(encoding='utf-8'))['id']: p.parent.name for p in MAPS.glob('*/map.json')}
imported = {m['source']: m for m in world['maps']}


def objects(o):
    return [(i, n) for i, n in enumerate(o['object_events'], 1) if n.get('type') != 'clone']


def test_counts_match_the_original():
    """Test 1: per map and in total, objects, flagged objects, distinct flags, hidden items and coord events."""
    totals = [0, 0, 0, 0]
    for m in world['maps']:
        o = original[m['id']]
        mine = objects(o)
        flagged = [n for _, n in mine if n.get('flag', '0') != '0']
        hidden = [e for e in o['bg_events'] if e['type'] == 'hidden_item']
        want = dict(objects=len(mine), flagged=len(flagged), flags=len({n['flag'] for n in flagged}),
                    hidden_items=len(hidden), coords=len(o['coord_events']))
        got = dict(objects=len(m['npcs']), flagged=sum(n['flag'] != '0' for n in m['npcs']),
                   flags=len({n['flag'] for n in m['npcs']} - {'0'}), hidden_items=len(m['hidden_items']),
                   coords=len(m['coords']))
        assert got == want == report[m['id']], (m['id'], got, want, report[m['id']])
        assert [(n['local_id'], n['at'], n['flag']) for n in m['npcs']] == \
            [(i, [n['x'], n['y']], n.get('flag', '0')) for i, n in mine], m['id']
        assert [(h['at'], h['item'], h['flag']) for h in m['hidden_items']] == \
            [([e['x'], e['y']], e['item'], e['flag']) for e in hidden], m['id']
        totals = [a + b for a, b in zip(totals, [want['objects'], want['flagged'], want['hidden_items'], want['coords']])]
    print('counts:', len(world['maps']), 'maps;', totals[0], 'objects,', totals[1], 'flagged,', totals[2], 'hidden items,',
          totals[3], 'coord events')


def test_the_runner_and_the_world_read_one_list():
    """Test 2: every object the script runner knows is an object of the world, and the other way round."""
    assert set(actors['maps']) == {m['id'] for m in world['maps']}
    for m in world['maps']:
        runner = [(a['local_id'], a['at'], a['script'], a['graphics']) for a in actors['maps'][m['id']]['objects']]
        field = [(n['local_id'], n['at'], n['script'], n['graphics']) for n in m['npcs']]
        assert runner == field, m['id']
        triggers = [(c['at'], c['script']) for c in m['coords'] if c['type'] == 'trigger']
        assert [(c['at'], c['script']) for c in actors['maps'][m['id']]['coords']] == triggers, m['id']


# The script commands whose first argument is a local id (scrcmd.c), and FireRed's two ids that are not objects.
LOCAL_ID_COMMANDS = ('applymovement', 'removeobject', 'addobject', 'setobjectxy', 'setobjectxyperm', 'showobjectat',
                     'hideobjectat', 'turnobject', 'setobjectmovementtype', 'moveobjectoffscreen', 'copyobjectxytoperm',
                     'faceplayer_object', 'resetobjectpriority', 'setobjectpriority')
NOT_OBJECTS = {'OBJ_EVENT_ID_PLAYER', 'OBJ_EVENT_ID_CAMERA', 'LOCALID_PLAYER', 'LOCALID_CAMERA', '255', '127', '0xFF', '0x7F'}


def test_every_local_id_a_script_names_is_imported():
    """Test 3: every local id an imported map's own scripts name is an imported object of that map."""
    checked = 0
    for source, m in imported.items():
        path = MAPS / source / 'scripts.inc'
        if not path.exists():
            continue
        names = {n.get('local_id'): i for i, n in objects(original[m['id']]) if n.get('local_id')}
        have = {n['local_id'] for n in m['npcs']}
        text = path.read_text(encoding='utf-8')
        # A script's own names for a value (".equ RIVAL_STARTER_ID, VAR_TEMP_4"): an id held in a variable is the
        # variable's, set from LOCALID_ names the script uses elsewhere.
        aliases = dict(re.findall(r'^\s*\.(?:equ|set)\s+(\w+)\s*,\s*(\w+)', text, re.M))
        for cmd, arg in re.findall(r'^\s*(' + '|'.join(LOCAL_ID_COMMANDS) + r')\s+(\w+)', text, re.M):
            arg = aliases.get(arg, arg)
            if arg in NOT_OBJECTS or arg.startswith('VAR_'):
                continue
            # A map's script may name another map's object (a neighbour's on the same screen); only its own are asked.
            if arg.startswith('LOCALID_') and arg not in names:
                continue
            local = names[arg] if arg in names else int(arg, 0)
            assert local in have, (source, cmd, arg, local)
            checked += 1
    assert checked > 100, checked
    print('local ids named by scripts:', checked)


def test_each_clone_s_own_object_is_imported():
    """Test 4: a clone stays out; the object it shows is imported on its own map (when that map is imported)."""
    clones = [(src, c) for src, m in imported.items() for c in original[m['id']]['object_events'] if c.get('type') == 'clone']
    asked = 0
    for src, c in clones:
        own = imported.get(by_const[c['target_map']])
        if own is None:
            continue
        names = {n.get('local_id'): i for i, n in objects(original[own['id']]) if n.get('local_id')}
        assert names[c['target_local_id']] in {n['local_id'] for n in own['npcs']}, (src, c)
        asked += 1
    assert asked >= 1
    print('clones:', len(clones), 'on imported maps,', asked, 'with their own map imported')


def test_every_trainer_a_map_battles_is_in_core():
    """Every trainer an imported map's scripts battle is a trainer of core.json (S-1: Anthony and Ben were not)."""
    keys = {t['key'] for t in core['trainers'].values()}
    battle = r'trainerbattle\w*\s+(?:\w+,\s*)?(TRAINER_\w+)'
    named = set()
    for source in imported:
        path = MAPS / source / 'scripts.inc'
        if path.exists():
            named |= set(re.findall(battle, path.read_text(encoding='utf-8')))
    # Most trainers' scripts are the shared data/scripts/trainers.inc, named by the imported objects.
    shared = re.split(r'^(\w+)::', (MAPS.parent / 'scripts/trainers.inc').read_text(encoding='utf-8'), flags=re.M)
    blocks = dict(zip(shared[1::2], shared[2::2]))
    for m in world['maps']:
        for n in m['npcs']:
            named |= set(re.findall(battle, blocks.get(n['script'], '')))
    assert {'TRAINER_YOUNGSTER_BEN', 'TRAINER_BUG_CATCHER_ANTHONY'} <= named
    assert named <= keys, sorted(named - keys)
    print('trainers battled on imported maps:', len(named))


def test_free_play_places_what_it_placed_before():
    """Test 8, the importer's side: the objects with no flag are exactly the ones placed before (the old rule)."""
    for m in world['maps']:
        assert [n['local_id'] for n in m['npcs'] if n['flag'] == '0'] == \
            [i for i, n in objects(original[m['id']]) if n.get('flag', '0') == '0'], m['id']


def test_every_imported_map_carries_the_floor_number_of_its_own_map_json():
    """D-956: world.json keeps each map's floor_number as FireRed's data/maps/<Map>/map.json gives it (the rooms import tells a way down by it)."""
    assert world['maps'] and len(world['maps']) == len(original)
    for m in world['maps']:
        assert isinstance(m['floor_number'], int) and m['floor_number'] == original[m['id']]['floor_number'], m['id']
    by = {m['id']: m['floor_number'] for m in world['maps']}
    assert by['rocket_hideout_b1f'] == -1 and by['underground_path_north_entrance'] == 0


if __name__ == '__main__':
    for name, fn in list(globals().items()):
        if name.startswith('test_'):
            fn()
            print('ok', name)
